//! Notices that a player left a game, from the game's connections alone.
//!
//! `D2R.exe` keeps one connection to port 1119 and one to port 443, the lobby.
//! In a game there is another one to port 443, which closes the moment the
//! player leaves. Other services may use that port as well, so one that ends
//! while another goes on says nothing. Neither the game's memory nor its
//! picture is read, and addresses never leave this module.

use std::collections::{HashMap, HashSet};

const GAME_PORT: u16 = 443;
/// Shorter connections belong to other services.
const SHORTEST_GAME_MS: i64 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Connection {
    pub local_port: u16,
    pub remote_port: u16,
    /// Milliseconds of the system clock.
    pub created: i64,
}

/// What the connections of a process have just told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Nothing,
    /// A connection of this age ended, but the game goes on.
    OtherEnded(i64),
    /// The game was left; its connection was this old.
    Left(i64),
}

#[derive(Default)]
struct Process {
    lobby: Option<Connection>,
    games: HashSet<Connection>,
}

#[derive(Default)]
pub(super) struct LeaveDetector {
    processes: HashMap<u32, Process>,
}

impl LeaveDetector {
    /// Takes the open outgoing connections of a process. Rather than end the
    /// timers of a game that goes on, it misses that one was left.
    pub(super) fn feed(&mut self, pid: u32, open: &[Connection], now: i64) -> Change {
        let process = self.processes.entry(pid).or_default();
        let mut open: Vec<Connection> = open
            .iter()
            .copied()
            .filter(|connection| connection.remote_port == GAME_PORT)
            .collect();
        open.sort_by_key(|connection| connection.created);

        // Losing the lobby is not leaving a game. What is opened next is it.
        process.lobby = process.lobby.filter(|lobby| open.contains(lobby));
        let age = |connection: &Connection| now - connection.created;
        let is_long = |connection: &&Connection| age(connection) >= SHORTEST_GAME_MS;
        let (kept, ended): (HashSet<Connection>, HashSet<Connection>) =
            process.games.iter().partition(|game| open.contains(game));
        let change = match ended.iter().filter(is_long).map(age).max() {
            None => Change::Nothing,
            Some(age) if kept.iter().any(|game| is_long(&game)) => Change::OtherEnded(age),
            Some(age) => Change::Left(age),
        };
        process.games = kept;
        for connection in open {
            if process.lobby == Some(connection) || process.games.contains(&connection) {
                continue;
            }
            if process.lobby.is_none() {
                process.lobby = Some(connection);
            } else {
                process.games.insert(connection);
            }
        }
        change
    }

    /// The process is gone; returns whether it was known.
    pub(super) fn ended(&mut self, pid: u32) -> bool {
        self.processes.remove(&pid).is_some()
    }
}

#[cfg(target_os = "windows")]
pub(super) use table::{open_connections, system_time};

#[cfg(target_os = "windows")]
mod table {
    use super::Connection;
    use std::ffi::c_void;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetExtendedTcpTable(
            table: *mut c_void,
            size: *mut u32,
            order: i32,
            family: u32,
            class: u32,
            reserved: u32,
        ) -> u32;
    }

    const IPV4: u32 = 2;
    const IPV6: u32 = 23;
    const OWNER_MODULE_CONNECTIONS: u32 = 7;
    const ESTABLISHED: u32 = 5;
    const INSUFFICIENT_BUFFER: u32 = 122;

    /// Rows start after the count, on the next multiple of eight.
    const HEADER: usize = 8;

    /// Byte offsets inside one row.
    struct Layout {
        size: usize,
        state: usize,
        local_port: usize,
        remote_address: usize,
        remote_port: usize,
        pid: usize,
        created: usize,
    }

    const ROW4: Layout = Layout {
        size: 160,
        state: 0,
        local_port: 8,
        remote_address: 12,
        remote_port: 16,
        pid: 20,
        created: 24,
    };
    const ROW6: Layout = Layout {
        size: 192,
        state: 48,
        local_port: 20,
        remote_address: 24,
        remote_port: 44,
        pid: 52,
        created: 56,
    };

    fn read(family: u32) -> Option<Vec<u8>> {
        let mut size = 0u32;
        let mut table = Vec::new();
        // The table can grow between two calls.
        for _ in 0..4 {
            let buffer = if table.is_empty() {
                std::ptr::null_mut()
            } else {
                table.as_mut_ptr() as *mut c_void
            };
            let result = unsafe {
                GetExtendedTcpTable(buffer, &mut size, 0, family, OWNER_MODULE_CONNECTIONS, 0)
            };
            match result {
                0 if !table.is_empty() => {
                    table.truncate(size as usize);
                    return Some(table);
                }
                0 | INSUFFICIENT_BUFFER => {
                    size += 4_096;
                    table = vec![0u8; size as usize];
                }
                _ => break,
            }
        }
        None
    }

    fn word(row: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(row[at..at + 4].try_into().expect("four bytes"))
    }

    /// Ports are stored in network order.
    fn port(row: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([row[at], row[at + 1]])
    }

    fn is_loopback(address: &[u8], family: u32) -> bool {
        if family == IPV4 {
            return address[0] == 127;
        }
        let mapped = address[..10].iter().all(|byte| *byte == 0)
            && address[10..12] == [0xFF, 0xFF]
            && address[12] == 127;
        mapped || (address[..15].iter().all(|byte| *byte == 0) && address[15] == 1)
    }

    /// Established connections to other computers, by process, or `None` if
    /// Windows did not tell: that must not look like all of them ended.
    pub(crate) fn open_connections(wanted: &[u32]) -> Option<Vec<(u32, Connection)>> {
        let mut found = Vec::new();
        for (family, layout) in [(IPV4, ROW4), (IPV6, ROW6)] {
            let table = read(family)?;
            if table.len() < HEADER {
                continue;
            }
            let count = word(&table, 0) as usize;
            for row in table[HEADER..].chunks_exact(layout.size).take(count) {
                let pid = word(row, layout.pid);
                if word(row, layout.state) != ESTABLISHED
                    || !wanted.contains(&pid)
                    || is_loopback(&row[layout.remote_address..], family)
                {
                    continue;
                }
                let created = &row[layout.created..layout.created + 8];
                let created = i64::from_le_bytes(created.try_into().expect("eight bytes"));
                found.push((
                    pid,
                    Connection {
                        local_port: port(row, layout.local_port),
                        remote_port: port(row, layout.remote_port),
                        created: created / 10_000,
                    },
                ));
            }
        }
        Some(found)
    }

    /// Now, on the clock connections are stamped with.
    pub(crate) fn system_time() -> i64 {
        // That clock starts in 1601.
        const BEFORE_1970_MS: i64 = 11_644_473_600_000;
        let since_1970 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        since_1970.as_millis() as i64 + BEFORE_1970_MS
    }
}
