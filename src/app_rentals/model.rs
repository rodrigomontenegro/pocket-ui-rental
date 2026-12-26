//! Rental ledger. A visit is deliberately held only by the open shop.
//! IDs group editions within one console. A loan still names the exact file to play.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use pocket_ui::curator::surprise::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Rules {
    pub offers: u16,
    pub per_system: BTreeMap<String, u16>,
    pub active: u16,
    pub visit: u16,
    pub days: u16,
    pub genre: u16,
    pub series: u16,
    pub cooldown: u16,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            offers: 5,
            per_system: BTreeMap::new(),
            active: 3,
            visit: 3,
            days: 7,
            genre: 2,
            series: 1,
            cooldown: 4,
        }
    }
}

impl Rules {
    pub fn normalize(&mut self) {
        self.offers = self.offers.clamp(1, 25);
        self.per_system.retain(|k, v| {
            *v = (*v).clamp(1, 25);
            !k.trim().is_empty()
        });
        self.active = self.active.clamp(1, 10);
        self.visit = self.visit.clamp(1, 10);
        self.days = self.days.clamp(1, 365);
        self.genre = self.genre.clamp(1, 10);
        self.series = self.series.clamp(1, 10);
        self.cooldown = self.cooldown.min(52);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Game {
    pub id: String,
    pub system: String,
    pub name: String,
    pub path: PathBuf,
}

pub(super) struct Candidate<'a> {
    pub game: Game,
    pub genre: Option<&'a str>,
    pub series: Option<&'a str>,
    pub preferred: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Progress {
    offers: u32,
    last: Option<i64>,
    completed: bool,
    replay: bool,
    until: Option<i64>,
}

impl Progress {
    fn weight(&self, cycle: i64) -> f64 {
        let novelty = if self.offers == 0 { 6.0 } else { 1.5 / (1.0 + f64::from(self.offers) * 0.35) };
        let recency = match self.last.map(|last| cycle.saturating_sub(last)) {
            Some(..=1) => 0.2,
            Some(2..=3) => 0.5,
            _ => 1.0,
        };
        (novelty * recency).max(0.05)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Loan {
    pub game: Game,
    pub since: u64,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(super) enum Outcome {
    Completed,
    Abandoned,
    Unfinished,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Return {
    pub loan: Loan,
    pub at: u64,
    pub outcome: Outcome,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Store {
    pub rules: Rules,
    cycle: Option<i64>,
    pub stock: Vec<Game>,
    pub loans: Vec<Loan>,
    pub history: Vec<Return>,
    progress: BTreeMap<String, Progress>,
}

impl Store {
    pub fn load(dir: &Path) -> io::Result<Self> {
        match std::fs::read(dir.join("rentals-v1.json")) {
            Ok(bytes) => {
                let mut store: Self = serde_json::from_slice(&bytes)?;
                store.rules.normalize();
                Ok(store)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        pocket_ui::fsutil::write_verified(&dir.join("rentals-v1.json"), &serde_json::to_vec(self)?)
    }

    // Preserve remaining cooldowns across a change of the calendar divisor.
    pub fn configure(&mut self, rules: Rules, day: i64) -> bool {
        let redraw = self.rules.offers != rules.offers
            || self.rules.per_system != rules.per_system
            || self.rules.genre != rules.genre
            || self.rules.series != rules.series
            || self.rules.days != rules.days;
        if self.rules.days != rules.days {
            let shift = day.div_euclid(i64::from(rules.days)) - day.div_euclid(i64::from(self.rules.days));
            for p in self.progress.values_mut() {
                p.last = p.last.map(|v| v.saturating_add(shift));
                p.until = p.until.map(|v| v.saturating_add(shift));
            }
        }
        self.rules = rules;
        if redraw {
            self.cycle = None;
        }
        redraw
    }

    pub fn begin_cycle(&mut self, day: i64) -> bool {
        let cycle = day.div_euclid(i64::from(self.rules.days));
        if self.cycle == Some(cycle) {
            return false;
        }
        self.stock.clear();
        self.cycle = Some(cycle);
        true
    }

    pub fn draw<'a>(&mut self, system: &str, games: impl Iterator<Item = Candidate<'a>>) {
        let Some(cycle) = self.cycle else { return };
        let seed = system
            .bytes()
            .fold(cycle as u64 ^ 0x52454e54, |s, b| s.wrapping_mul(31).wrapping_add(u64::from(b)));
        let mut rng = Rng::new(seed);
        let count = self.rules.per_system.get(system).copied().unwrap_or(self.rules.offers);
        let mut pool = Vec::new();
        let mut seen = HashMap::new();
        let active: HashSet<_> = self.loans.iter().map(|l| &l.game.id).collect();
        for game in games {
            let id = &game.game.id;
            if active.contains(id) {
                continue;
            }
            let p = self.progress.get(id).cloned().unwrap_or_default();
            if p.completed && !p.replay || p.until.is_some_and(|end| end > cycle) {
                continue;
            }
            let weight = p.weight(cycle);
            if let Some(&pos) = seen.get(id) {
                if game.preferred {
                    pool[pos] = (game, weight);
                }
            } else {
                seen.insert(id.clone(), pool.len());
                pool.push((game, weight));
            }
        }
        let mut genres = HashMap::new();
        let mut series = HashMap::new();
        for _ in 0..count {
            // Three tiers: both limits, then genre only, then any remaining title.
            let rank = |c: &Candidate<'_>| {
                if c.genre.is_some_and(|k| genres.get(k).copied().unwrap_or(0) >= self.rules.genre) {
                    2
                } else if c.series.is_some_and(|k| series.get(k).copied().unwrap_or(0) >= self.rules.series) {
                    1
                } else {
                    0
                }
            };
            let mut totals = [0.0; 3];
            for (game, weight) in &pool {
                totals[rank(game)] += weight;
            }
            let Some(tier) = totals.iter().position(|v| *v > 0.0) else { break };
            let mut pick = rng.unit() * totals[tier];
            let mut chosen = 0;
            for (i, (game, weight)) in pool.iter().enumerate() {
                if rank(game) != tier {
                    continue;
                }
                chosen = i;
                pick -= weight;
                if pick <= 0.0 {
                    break;
                }
            }
            let (c, _) = pool.swap_remove(chosen);
            if let Some(k) = c.genre {
                *genres.entry(k).or_insert(0u16) += 1;
            }
            if let Some(k) = c.series {
                *series.entry(k).or_insert(0u16) += 1;
            }
            let p = self.progress.entry(c.game.id.clone()).or_default();
            p.last = Some(cycle);
            p.offers = p.offers.saturating_add(1);
            self.stock.push(c.game);
        }
    }

    pub fn rent(&mut self, id: &str, visit: u16, now: u64) -> Result<(), &'static str> {
        if visit >= self.rules.visit {
            return Err("Visit limit reached");
        }
        if self.loans.len() >= usize::from(self.rules.active) {
            return Err("Return a game first");
        }
        let Some(pos) = self.stock.iter().position(|g| g.id == id) else {
            return Err("Unavailable");
        };
        if self.loans.iter().any(|l| l.game.id == id) {
            return Err("Unavailable");
        }
        self.loans.push(Loan {
            game: self.stock.remove(pos),
            since: now,
        });
        Ok(())
    }

    pub fn give_back(&mut self, pos: usize, outcome: Outcome, now: u64) {
        if pos >= self.loans.len() {
            return;
        }
        let loan = self.loans.remove(pos);
        let p = self.progress.entry(loan.game.id.clone()).or_default();
        match outcome {
            Outcome::Completed => {
                p.completed = true;
                p.until = None;
            }
            Outcome::Abandoned => p.until = self.cycle.map(|n| n.saturating_add(i64::from(self.rules.cooldown))),
            Outcome::Unfinished => {}
        }
        self.history.push(Return { loan, at: now, outcome });
    }

    pub fn replay(&self, id: &str) -> Option<bool> {
        self.progress.get(id).filter(|p| p.completed).map(|p| p.replay)
    }

    pub fn toggle_replay(&mut self, id: &str) {
        if let Some(p) = self.progress.get_mut(id).filter(|p| p.completed) {
            p.replay = !p.replay;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str) -> Candidate<'static> {
        Candidate {
            game: Game {
                id: id.into(),
                system: "gba".into(),
                name: id.into(),
                path: PathBuf::from(id),
            },
            genre: None,
            series: None,
            preferred: false,
        }
    }

    fn new_store() -> Store {
        let mut s = Store::default();
        assert!(s.begin_cycle(70));
        s.draw("gba", ["a", "b", "c", "d", "e", "f"].into_iter().map(candidate));
        s
    }

    #[test]
    fn defaults_and_boundaries_match_retro_rental() {
        let s = new_store();
        assert_eq!(s.stock.len(), 5);
        let mut r = s.rules;
        assert_eq!((r.offers, r.active, r.visit, r.days, r.genre, r.series, r.cooldown), (5, 3, 3, 7, 2, 1, 4));
        r.per_system.insert("gba".into(), 99);
        r.days = 0;
        r.cooldown = 0;
        r.normalize();
        assert_eq!((r.per_system["gba"], r.days, r.cooldown), (25, 1, 0));
    }

    #[test]
    fn a_visit_and_a_loan_are_different_limits() {
        let mut s = new_store();
        let ids: Vec<_> = s.stock.iter().map(|g| g.id.clone()).collect();
        assert!(s.rent("outside", 0, 0).is_err());
        for (i, id) in ids.iter().take(3).enumerate() {
            s.rent(id, i as u16, 100).unwrap();
        }
        assert!(s.rent(&ids[3], 0, 101).is_err());
        s.give_back(0, Outcome::Unfinished, 102);
        assert!(s.rent(&ids[3], 3, 103).is_err());
        assert!(s.rent(&ids[0], 0, 103).is_err());
        s.rent(&ids[3], 0, 104).unwrap();
        assert_eq!((s.history[0].loan.since, s.history[0].at), (100, 102));
        assert!(s.begin_cycle(77));
        s.draw("gba", ids.iter().map(|s| candidate(s)));
        assert_eq!(s.stock.len(), 2);
        assert_eq!(s.loans.len(), 3);
    }

    #[test]
    fn returns_cooldown_and_replay_control_the_next_shelf() {
        let mut s = new_store();
        let ids: Vec<_> = s.stock.iter().map(|g| g.id.clone()).collect();
        for (i, outcome) in [Outcome::Completed, Outcome::Abandoned, Outcome::Unfinished].into_iter().enumerate() {
            s.rent(&ids[i], 0, 5).unwrap();
            s.give_back(0, outcome, 10);
        }
        assert!(!s.begin_cycle(76));
        for cycle in 11..=14 {
            assert!(s.begin_cycle(cycle * 7));
            s.draw("gba", ids[..3].iter().map(|s| candidate(s)));
            assert_eq!(s.stock.len(), if cycle < 14 { 1 } else { 2 });
            assert!(s.stock.iter().any(|g| g.id == ids[2]));
            assert!(!s.stock.iter().any(|g| g.id == ids[0]));
        }
        s.toggle_replay(&ids[0]);
        s.begin_cycle(105);
        s.draw("gba", ids[..3].iter().map(|s| candidate(s)));
        assert_eq!(s.stock.len(), 3);
        s.toggle_replay(&ids[1]);
        assert_eq!(s.replay(&ids[1]), None);
    }

    #[test]
    fn prefers_a_version_and_relaxes_diversity_only_when_necessary() {
        let mut s = Store::default();
        s.rules.genre = 1;
        s.rules.per_system.insert("gba".into(), 2);
        s.begin_cycle(105);
        let mut games = ["a", "b", "c", "c"].map(candidate);
        for g in &mut games[..2] {
            g.genre = Some("sports");
            g.series = Some("cup");
        }
        games[3].preferred = true;
        games[3].game.path = "preferred".into();
        s.draw("gba", games.into_iter());
        assert_eq!(s.stock.len(), 2);
        assert!(s.stock.iter().any(|g| g.path == Path::new("preferred")));
        s.begin_cycle(112);
        s.draw(
            "gba",
            ["a", "b"].into_iter().map(|id| Candidate {
                genre: Some("sports"),
                series: Some("cup"),
                ..candidate(id)
            }),
        );
        assert_eq!(s.stock.len(), 2);
    }

    #[test]
    fn changing_rotation_keeps_remaining_cooldown() {
        let mut s = new_store();
        let id = s.stock[0].id.clone();
        s.rent(&id, 0, 0).unwrap();
        s.give_back(0, Outcome::Abandoned, 1);
        let mut r = s.rules.clone();
        r.days = 1;
        assert!(s.configure(r, 70));
        for day in 70..=74 {
            s.begin_cycle(day);
            s.draw("gba", std::iter::once(candidate(&id)));
            assert_eq!(s.stock.is_empty(), day < 74);
        }
        let mut r = s.rules.clone();
        r.active = 10;
        assert!(!s.configure(r, 74));
    }

    #[test]
    fn records_round_trip_without_writing_pocket_settings() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        std::fs::write(&settings, b"unchanged").unwrap();
        let mut s = new_store();
        s.rent(&s.stock[0].id.clone(), 0, 35).unwrap();
        s.save(dir.path()).unwrap();
        let mut loaded = Store::load(dir.path()).unwrap();
        assert!(!loaded.begin_cycle(75));
        assert_eq!(serde_json::to_value(&loaded).unwrap(), serde_json::to_value(&s).unwrap());
        let ledger = dir.path().join("rentals-v1.json");
        std::fs::write(&ledger, b"broken").unwrap();
        assert!(Store::load(dir.path()).is_err());
        assert_eq!(std::fs::read(ledger).unwrap(), b"broken");
        assert_eq!(std::fs::read(settings).unwrap(), b"unchanged");
    }

    #[test]
    fn new_and_long_unseen_games_get_higher_weight() {
        let p = Progress {
            offers: 1,
            last: Some(8),
            ..Progress::default()
        };
        assert!(p.weight(9) < p.weight(10) && p.weight(10) < p.weight(12));
        assert!(p.weight(12) < Progress::default().weight(12));
    }
}
