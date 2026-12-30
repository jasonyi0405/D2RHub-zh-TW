use super::{
    is_cancelled, AccountManager, CancellationTicket, InstanceRegistry, LaunchProcessGuard,
    LaunchResult, Ordering, Path, SharedState, WebTokenChangeMonitor,
};

// 登录按键不再设固定的 20 秒窗口：载入较慢的电脑（大型散装 Mod、-txt、机械硬盘、
// 多开同时载入）要超过 20 秒才会出现“按任意键开始”，固定窗口会让按键在标题画面
// 出现前就停止。改为一直发送，直到登录信号或 TCP 1119 出现，整体仍受 60 秒登录等待限制。
const LOGIN_KEY_INITIAL_DELAY: std::time::Duration = std::time::Duration::from_secs(2);
const LOGIN_KEY_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);
const LOGIN_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// 标题画面只有在收到按键后才会登录并连上 TCP 1119；看到任一登录迹象就停止按键，
/// 避免进入角色选择后继续按回车。
pub(super) fn login_keys_still_needed(login_signal_ready: bool, tcp_1119_seen: bool) -> bool {
    !login_signal_ready && !tcp_1119_seen
}

pub(super) fn login_key_attempt_should_log(
    attempt: u32,
    previous: Option<crate::infrastructure::system::LoginKeyDelivery>,
    current: crate::infrastructure::system::LoginKeyDelivery,
) -> bool {
    attempt == 1 || attempt.is_multiple_of(10) || previous != Some(current)
}

pub(super) fn login_key_attempt_message(
    attempt: u32,
    delivery: crate::infrastructure::system::LoginKeyDelivery,
) -> String {
    use crate::infrastructure::system::LoginKeyDelivery;
    match delivery {
        LoginKeyDelivery::Posted => {
            format!("持续发送登录按键：第 {attempt} 次，已送达游戏窗口")
        }
        LoginKeyDelivery::WindowNotFound => {
            format!("持续发送登录按键：第 {attempt} 次，尚未找到游戏窗口")
        }
        LoginKeyDelivery::PostRejected => {
            format!("持续发送登录按键：第 {attempt} 次，游戏窗口拒收按键")
        }
    }
}

const MUTEX_NAME: &str = "DiabloII Check For Other Instances";

/// Both signals are required. They can arrive in either order.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LoginStage {
    WaitingForBoth,
    WaitingForLogin,
    WaitingForMutex,
    Ready,
}

impl LoginStage {
    pub(super) fn observe(login: bool, mutex_closed: bool) -> Self {
        match (login, mutex_closed) {
            (false, false) => Self::WaitingForBoth,
            (false, true) => Self::WaitingForLogin,
            (true, false) => Self::WaitingForMutex,
            (true, true) => Self::Ready,
        }
    }
}

#[derive(Default)]
pub(super) struct MutexRemovalState {
    closed: std::sync::atomic::AtomicBool,
    found_once: std::sync::atomic::AtomicBool,
    last_error: std::sync::Mutex<Option<String>>,
}

impl MutexRemovalState {
    fn record_found(&self) {
        self.found_once.store(true, Ordering::SeqCst);
    }

    fn record_error(&self, error: impl Into<String>) {
        if let Ok(mut last_error) = self.last_error.lock() {
            *last_error = Some(error.into());
        }
    }

    fn confirm_closed(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    pub(super) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn diagnostics(&self) -> String {
        if self.is_closed() {
            return "已清除".to_string();
        }
        let last_error = self.last_error.lock().ok().and_then(|error| error.clone());
        if !self.found_once.load(Ordering::SeqCst) {
            return last_error
                .map(|error| format!("未检测到 (最近错误: {error})"))
                .unwrap_or_else(|| "未检测到".to_string());
        }
        last_error
            .map(|error| format!("已检测到但未能确认清除 ({error})"))
            .unwrap_or_else(|| "已检测到但未能确认清除".to_string())
    }
}

// Abort on every return path, including when the parent launch future is dropped.
pub(super) struct LaunchBackgroundTask(pub(super) tokio::task::JoinHandle<()>);
impl LaunchBackgroundTask {
    pub(super) async fn stop(mut self) {
        self.abort();
        let _ = (&mut self.0).await;
    }

    fn abort(&self) {
        self.0.abort();
    }
}
impl Drop for LaunchBackgroundTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(super) fn spawn_mutex_removal(
    state: &SharedState,
    cancellation_ticket: CancellationTicket,
    pid: u32,
    executable: &Path,
    mutex_state: std::sync::Arc<MutexRemovalState>,
) -> LaunchBackgroundTask {
    let state_clone = state.clone();
    let process = crate::infrastructure::system::LaunchProcessGuard::capture(pid, executable);
    LaunchBackgroundTask(tokio::spawn(async move {
        let mut closed_at_least_once = false;
        for _ in 0..120 {
            if is_cancelled(&state_clone, cancellation_ticket)
                || !process.as_ref().is_some_and(|process| process.is_running())
            {
                break;
            }
            match crate::infrastructure::system::find_mutex_handle(pid, MUTEX_NAME) {
                Ok(Some(hid)) => {
                    mutex_state.record_found();
                    match crate::infrastructure::system::close_handle(pid, &hid) {
                        Ok(()) => {
                            closed_at_least_once = true;
                            match crate::infrastructure::system::find_mutex_handle(pid, MUTEX_NAME)
                            {
                                Ok(None) => {
                                    mutex_state.confirm_closed();
                                    break;
                                }
                                Ok(Some(_)) => {
                                    mutex_state.record_error("关闭后仍检测到互斥句柄");
                                }
                                Err(error) => {
                                    mutex_state
                                        .record_error(format!("确认互斥句柄清除失败: {error}"));
                                }
                            }
                        }
                        Err(error) => {
                            mutex_state.record_error(error.to_string());
                        }
                    }
                }
                Ok(None) if closed_at_least_once => {
                    mutex_state.confirm_closed();
                    break;
                }
                Ok(None) => {}
                Err(error) => {
                    mutex_state.record_error(error.to_string());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
    }))
}

/// Close the single-instance event a running game holds. Returns whether it held one.
fn release_instance_event(pid: u32, event_name: &str) -> Result<bool, crate::error::AppError> {
    let mut released = false;
    let mut last_error = None;
    for attempt in 0..4 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        match crate::infrastructure::system::find_mutex_handle(pid, event_name) {
            Ok(None) => return Ok(released),
            Ok(Some(handle)) => match crate::infrastructure::system::close_handle(pid, &handle) {
                Ok(()) => released = true,
                Err(error) => last_error = Some(error),
            },
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error
        .unwrap_or_else(|| crate::error::AppError::Unknown("关闭后仍检测到互斥句柄".into())))
}

/// Hub clears the event of the games it starts. A game started from Steam or
/// Battle.net keeps it, and every later D2R.exe then exits by itself. Call this
/// right before a launch command so such games no longer block it.
pub(super) async fn release_running_games(emit: impl Fn(&str, &str, &str)) {
    let outcome = tokio::task::spawn_blocking(|| {
        let games = || crate::infrastructure::system::snapshot_processes("D2R.exe".into());
        let mut released = 0usize;
        let mut failed = Vec::new();
        for pid in games() {
            match release_instance_event(pid, MUTEX_NAME) {
                Ok(true) => released += 1,
                Ok(false) => {}
                Err(error) => failed.push((pid, error)),
            }
        }
        if !failed.is_empty() {
            // A game that closed during the scan is no obstacle.
            let running = games();
            failed.retain(|(pid, _)| running.contains(pid));
        }
        (released, failed)
    })
    .await;
    let Ok((released, failed)) = outcome else {
        crate::logger::log_msg("WARN", "Launch", "检查已运行游戏的单实例限制时线程异常");
        return;
    };
    if released > 0 {
        emit(
            "mutex",
            "running",
            &format!("已解除 {released} 个已运行游戏的单实例限制"),
        );
    }
    for (pid, error) in failed {
        crate::logger::log_msg(
            "WARN",
            "Launch",
            &format!("解除游戏 (PID: {pid}) 的单实例限制失败: {error}"),
        );
        emit(
            "mutex",
            "warning",
            &format!("无法解除已运行游戏 (PID: {pid}) 的单实例限制；如果新游戏打不开，请先关闭它"),
        );
    }
}

pub(super) struct LaunchedAccountGame<'a> {
    account_id: &'a str,
    pid: u32,
    process: Option<LaunchProcessGuard>,
}

impl<'a> LaunchedAccountGame<'a> {
    pub(super) fn capture(account_id: &'a str, pid: u32, executable: &Path) -> Self {
        Self {
            account_id,
            pid,
            process: LaunchProcessGuard::capture(pid, executable),
        }
    }

    fn check_running(&self, instances: &InstanceRegistry) -> Result<(), &'static str> {
        if let Some(process) = &self.process {
            if process.is_running() {
                return Ok(());
            }
            if process.has_exited() {
                instances.remove_if_pid(self.account_id, self.pid);
            }
        }
        Err("原游戏进程已退出或无法确认存活，已停止启动队列")
    }

    pub(super) async fn finish(
        self,
        state: &SharedState,
        cancellation_ticket: CancellationTicket,
        accounts_dir: &str,
        mutex_state: &MutexRemovalState,
        emit: impl Fn(&str, &str, &str),
        on_success: impl FnOnce(),
    ) -> LaunchResult {
        let accounts_dir = accounts_dir.to_owned();
        let account_id = self.account_id.to_owned();
        let _ = tokio::task::spawn_blocking(move || {
            if let Ok(mut meta) = AccountManager::load_meta(&accounts_dir, &account_id) {
                meta.last_launched_at = Some(chrono::Utc::now().to_rfc3339());
                let _ = AccountManager::save_meta(&accounts_dir, &meta);
            }
        })
        .await;

        if let Err(error) = self.check_running(state.multi_instance().instances()) {
            emit("done", "error", error);
            return LaunchResult {
                account_id: self.account_id.to_owned(),
                success: false,
                d2r_pid: None,
                error: Some(error.to_owned()),
                mutex_killed: false,
            };
        }

        if is_cancelled(state, cancellation_ticket) {
            emit("done", "error", "已取消");
            return LaunchResult {
                account_id: self.account_id.to_owned(),
                success: false,
                d2r_pid: Some(self.pid),
                error: Some("已取消".into()),
                mutex_killed: mutex_state.is_closed(),
            };
        }
        on_success();
        emit("done", "ok", "启动完成");
        LaunchResult {
            account_id: self.account_id.to_owned(),
            success: true,
            d2r_pid: Some(self.pid),
            error: None,
            mutex_killed: mutex_state.is_closed(),
        }
    }
}

pub(super) async fn wait_for_game_login(
    state: &SharedState,
    cancellation_ticket: CancellationTicket,
    game: &LaunchedAccountGame<'_>,
    monitor: Option<&WebTokenChangeMonitor>,
    mutex_state: &MutexRemovalState,
    d2r_started_at: std::time::Instant,
    emit: impl Fn(&str, &str, &str),
) -> Result<(), String> {
    let start = std::time::Instant::now();
    let key_start = d2r_started_at + LOGIN_KEY_INITIAL_DELAY;
    let mut next_key_send = key_start;
    let mut stage = LoginStage::WaitingForBoth;
    let mut key_attempts = 0u32;
    let mut last_key_delivery = None;
    let mut tcp_seen = false;
    let mut next_tcp_sample = start;
    loop {
        if is_cancelled(state, cancellation_ticket) {
            return Err("启动已取消".into());
        }
        if let Err(error) = game.check_running(state.multi_instance().instances()) {
            return Err(error.to_owned());
        }
        if !tcp_seen && std::time::Instant::now() >= next_tcp_sample {
            tcp_seen = crate::infrastructure::game_tcp::check_game_connected(game.pid);
            next_tcp_sample = std::time::Instant::now() + std::time::Duration::from_secs(1);
            if tcp_seen {
                let login_pending = matches!(
                    stage,
                    LoginStage::WaitingForBoth | LoginStage::WaitingForLogin
                );
                emit(
                    "connect",
                    "running",
                    if monitor.is_some() && login_pending {
                        "当前游戏 PID 已建立 TCP 1119 连接，停止登录按键"
                    } else {
                        "当前游戏 PID 已建立 TCP 1119 连接"
                    },
                );
            }
        }
        let changed = match monitor {
            Some(token) => token.changed()?,
            None => tcp_seen,
        };
        let observed = LoginStage::observe(changed, mutex_state.is_closed());
        if observed != stage {
            stage = observed;
            match stage {
                LoginStage::WaitingForBoth => {
                    emit("login", "running", "等待登录信号和互斥句柄清除")
                }
                LoginStage::WaitingForLogin => {
                    emit("login", "running", "互斥句柄已清除，正在等待登录信号")
                }
                LoginStage::WaitingForMutex => {
                    emit("login", "running", "已确认登录信号，正在等待互斥句柄清除")
                }
                LoginStage::Ready => {
                    emit("login", "ok", "已确认登录信号和互斥句柄清除");
                    return Ok(());
                }
            }
        }
        if start.elapsed() >= LOGIN_WAIT_TIMEOUT {
            let token_status = monitor
                .map(|token| {
                    format!(
                        "WEB_TOKEN 已变化 {}/{} 次；",
                        token.change_count().unwrap_or_default(),
                        token.required_changes()
                    )
                })
                .unwrap_or_default();
            return Err(format!(
                "等待登录与互斥清除超时：{token_status}互斥句柄 {}；TCP 1119 {}；已停止队列",
                mutex_state.diagnostics(),
                if tcp_seen { "已观测" } else { "未观测" }
            ));
        }
        let now = std::time::Instant::now();
        if login_keys_still_needed(changed, tcp_seen) && now >= next_key_send {
            let delivery = crate::infrastructure::system::post_login_keys(game.pid);
            key_attempts += 1;
            if login_key_attempt_should_log(key_attempts, last_key_delivery, delivery) {
                emit(
                    "connect",
                    "running",
                    &login_key_attempt_message(key_attempts, delivery),
                );
            }
            last_key_delivery = Some(delivery);
            next_key_send = now + LOGIN_KEY_INTERVAL;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::release_instance_event;
    use std::io::BufRead;

    /// Whether a new process would find the event, which is how a second game decides to exit.
    fn event_exists(name: &str) -> bool {
        extern "system" {
            fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> *mut std::ffi::c_void;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let handle = OpenEventW(0x0010_0000, 0, wide.as_ptr());
            if handle.is_null() {
                return false;
            }
            CloseHandle(handle);
            true
        }
    }

    struct Holder(std::process::Child);
    impl Drop for Holder {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn event_held_by_a_game_hub_did_not_start_is_released_and_the_game_keeps_running() {
        let name = format!("D2RHub Release Test {}", uuid::Uuid::new_v4());
        let script = format!(
            "$e = New-Object Threading.EventWaitHandle($false, 'ManualReset', '{name}'); \
             [Console]::Out.WriteLine('ready'); [Console]::Out.Flush(); \
             Start-Sleep -Seconds 60; $e.Dispose()"
        );
        let mut holder = Holder(
            std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut line = String::new();
        std::io::BufReader::new(holder.0.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line.trim(), "ready");
        assert!(event_exists(&name));

        let pid = holder.0.id();
        assert!(release_instance_event(pid, &name).unwrap());
        assert!(!event_exists(&name));
        assert!(holder.0.try_wait().unwrap().is_none());
        assert!(!release_instance_event(pid, &name).unwrap());
    }
}
