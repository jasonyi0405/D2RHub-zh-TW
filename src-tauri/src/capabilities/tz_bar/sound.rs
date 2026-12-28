//! The chime and the Windows voice of a reminder, on a thread that ends with
//! it. Nothing of the speech components is loaded while the voice is off.

use crate::capabilities::game_overlay::Language;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::thread::JoinHandle;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_NOSTOP};
use windows::Win32::Media::Speech::{
    ISpObjectToken, ISpVoice, SpObjectToken, SpVoice, SPF_ASYNC, SPF_IS_NOT_XML,
    SPF_PURGEBEFORESPEAK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

const VOICES: &str = r"SOFTWARE\Microsoft\Speech\Voices\Tokens";
const SAMPLE_RATE: u32 = 22_050;
const CHIME_MS: u64 = 700;

/// Two soft bell tones, made here so that no recording has to be shipped.
static CHIME: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let samples = (u64::from(SAMPLE_RATE) * CHIME_MS / 1000) as usize;
    let tone = |at: f64, start: f64, pitch: f64| {
        let since = at - start;
        if since < 0.0 {
            return 0.0;
        }
        let attack = (since / 0.004).min(1.0);
        let turn = std::f64::consts::TAU * pitch * since;
        attack * (-since * 7.0).exp() * (turn.sin() + 0.3 * (turn * 2.0).sin())
    };
    let mut wave = Vec::with_capacity(44 + samples * 2);
    let data = (samples * 2) as u32;
    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + data).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16u32.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wave.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wave.extend_from_slice(&2u16.to_le_bytes());
    wave.extend_from_slice(&16u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&data.to_le_bytes());
    for sample in 0..samples {
        let at = sample as f64 / f64::from(SAMPLE_RATE);
        let value = tone(at, 0.0, 880.0) + tone(at, 0.14, 1_318.5);
        wave.extend_from_slice(&((value * 0.22 * 32_767.0) as i16).to_le_bytes());
    }
    wave
});

/// Windows language ids in the order they are tried.
fn languages(language: Language) -> &'static [u16] {
    match language {
        Language::Traditional => &[0x0404, 0x0C04, 0x1404, 0x0804, 0x1004],
        Language::Simplified => &[0x0804, 0x1004, 0x0404, 0x0C04, 0x1404],
        Language::English => &[0x0409, 0x0809, 0x0C09, 0x1009, 0x4009],
    }
}

/// `Language` attributes list one or more hexadecimal ids: `409;9`.
fn speaks(attribute: &str, wanted: u16) -> bool {
    attribute
        .split(';')
        .any(|id| u16::from_str_radix(id.trim(), 16) == Ok(wanted))
}

fn best_voice(voices: &[(String, String)], language: Language) -> Option<String> {
    languages(language).iter().find_map(|wanted| {
        voices
            .iter()
            .find(|(_, attribute)| speaks(attribute, *wanted))
            .map(|(id, _)| id.clone())
    })
}

/// The installed voice for a language, read from the registry only.
fn installed_voice(language: Language) -> Option<String> {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    let tokens = machine.open_subkey_with_flags(VOICES, KEY_READ).ok()?;
    let voices: Vec<(String, String)> = tokens
        .enum_keys()
        .flatten()
        .filter_map(|name| {
            let attributes = tokens.open_subkey(format!(r"{name}\Attributes")).ok()?;
            let language: String = attributes.get_value("Language").ok()?;
            Some((format!(r"HKEY_LOCAL_MACHINE\{VOICES}\{name}"), language))
        })
        .collect();
    best_voice(&voices, language)
}

pub(crate) fn has_voice(language: Language) -> bool {
    installed_voice(language).is_some()
}

pub(crate) struct Speech {
    pub text: String,
    pub language: Language,
    /// 0 to 100.
    pub volume: u32,
}

/// One reminder being heard. Dropping it silences it and waits for its end.
pub(crate) struct Playing {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Playing {
    pub(crate) fn start(chime: bool, speech: Option<Speech>) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let thread = std::thread::Builder::new()
            .name("tz-bar-reminder".to_string())
            .spawn(move || {
                if chime {
                    play_chime(&signal);
                }
                if let Some(speech) = speech.filter(|_| !signal.load(Ordering::Acquire)) {
                    if let Err(error) = speak(&speech, &signal) {
                        super::log("WARN", &format!("语音提醒失败：{error}"));
                    }
                }
            })
            .map_err(|error| super::log("ERROR", &format!("创建提醒线程失败：{error}")))
            .ok()?;
        Some(Self {
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn is_over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn wait(milliseconds: u64, stop: &AtomicBool) {
    for _ in 0..milliseconds / 20 {
        if stop.load(Ordering::Acquire) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn play_chime(stop: &AtomicBool) {
    // The samples live as long as the program, as asynchronous playing needs.
    let samples: &'static [u8] = CHIME.as_slice();
    let played = unsafe {
        PlaySoundW(
            PCWSTR(samples.as_ptr().cast()),
            None,
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_NOSTOP,
        )
    };
    if !played.as_bool() {
        super::log("WARN", "播放提示音失败");
        return;
    }
    wait(CHIME_MS + 100, stop);
}

struct Com;

impl Com {
    fn enter() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map(|()| Self)
            .map_err(|error| format!("CoInitializeEx: {error}"))
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn speak(speech: &Speech, stop: &AtomicBool) -> Result<(), String> {
    let id = installed_voice(speech.language).ok_or("没有能用的语音")?;
    let failed = |what: &'static str| move |error: windows::core::Error| format!("{what}: {error}");
    let _com = Com::enter()?;
    unsafe {
        let token: ISpObjectToken =
            CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL).map_err(failed("SpObjectToken"))?;
        token
            .SetId(PCWSTR::null(), &HSTRING::from(id), false)
            .map_err(failed("SetId"))?;
        let voice: ISpVoice =
            CoCreateInstance(&SpVoice, None, CLSCTX_ALL).map_err(failed("SpVoice"))?;
        voice.SetVoice(&token).map_err(failed("SetVoice"))?;
        voice
            .SetVolume(speech.volume.min(100) as u16)
            .map_err(failed("SetVolume"))?;
        voice
            .Speak(
                &HSTRING::from(speech.text.as_str()),
                (SPF_ASYNC.0 | SPF_IS_NOT_XML.0) as u32,
                None,
            )
            .map_err(failed("Speak"))?;
        // A minute is far more than any sentence needs.
        for _ in 0..1_200 {
            if voice.WaitUntilDone(50).is_ok() && is_done(&voice) {
                return Ok(());
            }
            if stop.load(Ordering::Acquire) {
                let _ = voice.Speak(PCWSTR::null(), SPF_PURGEBEFORESPEAK.0 as u32, None);
                return Ok(());
            }
        }
        Err("语音没有结束".to_string())
    }
}

/// `WaitUntilDone` reports a timeout as success, so ask for the state.
unsafe fn is_done(voice: &ISpVoice) -> bool {
    use windows::Win32::Media::Speech::{SPRS_DONE, SPVOICESTATUS};
    let mut status = SPVOICESTATUS::default();
    voice.GetStatus(&mut status, std::ptr::null_mut()).is_ok()
        && status.dwRunningState == SPRS_DONE.0 as u32
}

#[cfg(test)]
pub(super) mod probe {
    use super::*;

    pub(crate) fn best(voices: &[(&str, &str)], language: Language) -> Option<String> {
        let voices: Vec<(String, String)> = voices
            .iter()
            .map(|(id, languages)| (id.to_string(), languages.to_string()))
            .collect();
        best_voice(&voices, language)
    }

    pub(crate) fn chime() -> &'static [u8] {
        &CHIME
    }
}
