//! Decides when a favourite place is worth a reminder. Every occasion counts
//! once, however often the data is fetched again.

use super::zones::{Favorites, Picked, Zone};
use crate::capabilities::game_overlay::Language;
use std::collections::VecDeque;

const SOON_SECONDS: i64 = 5 * 60;
/// Later than this it is no longer "in five minutes", for example after the
/// computer slept.
const SOON_GRACE_SECONDS: i64 = 30;
const REMEMBERED: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Occasion {
    Started,
    Queued,
    Soon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    occasion: Occasion,
    start: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Alert {
    pub current: bool,
    pub next: bool,
    /// What to say, in order.
    pub occasions: Vec<(Occasion, Zone)>,
}

#[derive(Default)]
pub(super) struct Alerts {
    seen: VecDeque<Seen>,
}

impl Alerts {
    /// Called every second with what the bar shows.
    pub(super) fn observe(
        &mut self,
        now: i64,
        picked: &Picked<'_>,
        favorites: &Favorites,
    ) -> Option<Alert> {
        let mut alert = Alert::default();
        if let Some(current) = picked.current {
            if self.is_new(Occasion::Started, current.start) && current.is_favorite(favorites) {
                alert.current = true;
                alert.occasions.push((Occasion::Started, current.clone()));
            }
        }
        if let Some(next) = picked.next {
            let favorite = next.is_favorite(favorites);
            let left = next.start - now;
            let queued = self.is_new(Occasion::Queued, next.start);
            let soon = left <= SOON_SECONDS && self.is_new(Occasion::Soon, next.start);
            // A round first heard of this late is announced once, not twice.
            let occasion = if queued {
                Some(Occasion::Queued)
            } else {
                (soon && left > SOON_SECONDS - SOON_GRACE_SECONDS).then_some(Occasion::Soon)
            };
            if let Some(occasion) = occasion.filter(|_| favorite) {
                alert.next = true;
                alert.occasions.push((occasion, next.clone()));
            }
        }
        (alert.current || alert.next).then_some(alert)
    }

    fn is_new(&mut self, occasion: Occasion, start: i64) -> bool {
        let seen = Seen { occasion, start };
        if self.seen.contains(&seen) {
            return false;
        }
        if self.seen.len() == REMEMBERED {
            self.seen.pop_front();
        }
        self.seen.push_back(seen);
        true
    }
}

/// The sentence for one occasion. Only the favourite places are named.
pub(super) fn sentence(
    occasion: Occasion,
    zone: &Zone,
    favorites: &Favorites,
    language: Language,
) -> String {
    let places = zone.favorite_places(favorites, language);
    let separator = language.choose(["、", "、", ", "]);
    let names = places[..places.len().min(2)].join(separator);
    match occasion {
        Occasion::Started => language.choose([
            format!("最愛場景{names}，已經開始"),
            format!("最爱场景{names}，已经开始"),
            format!("Favorite zone {names} has started"),
        ]),
        Occasion::Soon => language.choose([
            format!("最愛場景{names}，五分鐘後開始"),
            format!("最爱场景{names}，五分钟后开始"),
            format!("Favorite zone {names} starts in five minutes"),
        ]),
        Occasion::Queued => language.choose([
            format!("下一個是最愛場景{names}"),
            format!("下一个是最爱场景{names}"),
            format!("Next is favorite zone {names}"),
        ]),
    }
}
