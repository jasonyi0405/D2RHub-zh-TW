//! Notices that a player left a game, from the game's connections alone.
//!
//! `D2R.exe` keeps one connection to port 1119 and at least one to port 443,
//! for the lobby. In a game there is another one to port 443, which closes the
//! moment the player leaves. Other services use that port as well. Some of them
//! are known by their address. If an unknown one goes on when another ends,
//! either could have been the game; that shows once the player is in the next.
//! Neither the game's memory nor its picture is read, and addresses never leave
//! this module.

use std::collections::{HashMap, HashSet};

const GAME_PORT: u16 = 443;
/// Shorter connections belong to other services.
const SHORTEST_GAME_MS: i64 = 5_000;
/// Something else opened this long after a connection ended is not the next game.
const REJOIN_MS: i64 = 180_000;
/// Blizzard's own services on that port. Several public tools that show the
/// address of the game server leave out the same ones: two that are always
/// open, then the lobbies of Europe, Asia and America.
const SERVICES: [&[u8]; 7] = [
    &[24, 105, 29, 76],
    &[34, 117, 122, 6],
    &[37, 244, 28],
    &[37, 244, 54],
    &[117, 52, 35],
    &[137, 221, 105],
    &[137, 221, 106],
];
/// What comes before an IPv4 address that is written as an IPv6 one.
const IPV4_PREFIX: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF];

/// Only good for comparing. It cannot be printed, so it never gets into a log.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Address([u8; 16]);

impl Address {
    pub(super) fn v4(address: [u8; 4]) -> Self {
        let mut whole = [0; 16];
        whole[..12].copy_from_slice(&IPV4_PREFIX);
        whole[12..].copy_from_slice(&address);
        Self(whole)
    }

    fn is_service(self) -> bool {
        self.0[..12] == IPV4_PREFIX && SERVICES.iter().any(|known| self.0[12..].starts_with(known))
    }
}

impl std::fmt::Debug for Address {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Address")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Connection {
    pub local_port: u16,
    pub remote_port: u16,
    pub remote: Address,
    /// Milliseconds of the system clock.
    pub created: i64,
}

impl Connection {
    fn is_long(&self, now: i64) -> bool {
        now - self.created >= SHORTEST_GAME_MS
    }
}

/// What the connections of a process have just told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Nothing,
    /// A connection of this age ended, but another goes on.
    OtherEnded(i64),
    /// The game was left; its connection was this old.
    Left(i64),
    /// The player is in another game, whose connection began at this time.
    NextGame(i64),
}

/// Connections that ended while others went on, so it is not clear which of
/// them was the game.
struct Ended {
    at: i64,
    addresses: HashSet<Address>,
    kept: HashSet<Connection>,
}

#[derive(Default)]
struct Process {
    /// The lobby, and what has turned out to be no game.
    services: HashSet<Connection>,
    service_addresses: HashSet<Address>,
    games: HashSet<Connection>,
    ended: Option<Ended>,
}

impl Process {
    fn add_service(&mut self, connection: Connection) {
        self.services.insert(connection);
        self.service_addresses.insert(connection.remote);
    }

    /// Whether a new connection answers what ended before. A service comes back
    /// to its address; the next game is on another server.
    fn next_game(&mut self, now: i64) -> Option<i64> {
        let ended = self.ended.as_ref()?;
        let next = self
            .games
            .iter()
            .filter(|it| !ended.kept.contains(it) && !ended.addresses.contains(&it.remote))
            .filter(|it| it.is_long(now) && it.created - ended.at <= REJOIN_MS)
            .map(|it| it.created)
            .min()?;
        // What stayed open from one game to the next is neither.
        let ended = self.ended.take()?;
        for service in ended.kept {
            if self.games.remove(&service) {
                self.add_service(service);
            }
        }
        Some(next)
    }
}

#[derive(Default)]
pub(super) struct LeaveDetector {
    processes: HashMap<u32, Process>,
}

impl LeaveDetector {
    /// Takes the open outgoing connections of a process.
    pub(super) fn feed(&mut self, pid: u32, open: &[Connection], now: i64) -> Change {
        let process = self.processes.entry(pid).or_default();
        let on_port = |connection: &&Connection| connection.remote_port == GAME_PORT;
        let (known, mut open): (Vec<Connection>, Vec<Connection>) = open
            .iter()
            .filter(on_port)
            .partition(|connection| connection.remote.is_service());
        open.sort_by_key(|connection| connection.created);

        let is_open = |connection: &&Connection| open.contains(connection);
        let (services, lost): (HashSet<Connection>, HashSet<Connection>) =
            process.services.iter().partition(is_open);
        let (kept, ended): (HashSet<Connection>, HashSet<Connection>) =
            process.games.iter().partition(is_open);
        process.services = services;
        process.games = kept.clone();

        let age = |of: &HashSet<Connection>| {
            let long = of.iter().filter(|connection| connection.is_long(now));
            long.map(|connection| now - connection.created).max()
        };
        let mut change = Change::Nothing;
        if let Some(age_ended) = age(&ended) {
            if age(&kept).is_none() {
                process.ended = None;
                change = Change::Left(age_ended);
            } else {
                let before = process.ended.take();
                let mut addresses = before
                    .filter(|before| now - before.at <= REJOIN_MS)
                    .map_or_else(HashSet::new, |before| before.addresses);
                addresses.extend(ended.iter().map(|connection| connection.remote));
                process.ended = Some(Ended {
                    at: now,
                    addresses,
                    kept: kept.into_iter().filter(|it| it.is_long(now)).collect(),
                });
                change = Change::OtherEnded(age_ended);
            }
        } else if open.is_empty() {
            // Losing the lobby is not leaving a game, unless it was the last
            // one: then it was the game, or there is none.
            if let Some(age_lost) = age(&lost) {
                change = Change::Left(age_lost);
            }
        }

        for connection in open {
            if process.services.contains(&connection) || process.games.contains(&connection) {
                continue;
            }
            // Without a lobby, what is opened next is it.
            let is_lobby = process.services.is_empty() && known.is_empty();
            if is_lobby || process.service_addresses.contains(&connection.remote) {
                process.add_service(connection);
            } else {
                process.games.insert(connection);
            }
        }
        if change == Change::Nothing {
            if let Some(began) = process.next_game(now) {
                change = Change::NextGame(began);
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
    use super::{Address, Connection};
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
                let remote = &row[layout.remote_address..];
                let remote = if family == IPV4 {
                    Address::v4([remote[0], remote[1], remote[2], remote[3]])
                } else {
                    Address(remote[..16].try_into().expect("sixteen bytes"))
                };
                let created = &row[layout.created..layout.created + 8];
                let created = i64::from_le_bytes(created.try_into().expect("eight bytes"));
                found.push((
                    pid,
                    Connection {
                        local_port: port(row, layout.local_port),
                        remote_port: port(row, layout.remote_port),
                        remote,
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
