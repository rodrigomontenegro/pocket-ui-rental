//! A voluntary loan desk inside Curator. Only this page owns a visit.
//! Never edits library.json, emulator choices, game files or saves.
mod model;

use super::app_curator::Page;
use super::{stripe, system_short, window_start, App, Item, CANCEL, CONFIRM, NU_BTN_PAD, NU_PAD};
use model::{Candidate, Game, Outcome, Rules, Store};
use pocket_ui::curator::features::Axis;
use pocket_ui::gfx::Canvas;
use pocket_ui::i18n::tr;
use pocket_ui::pad::Button;
use pocket_ui::palette::pal;
use pocket_ui::text::Face;
use pocket_ui::touch::Area;
use pocket_ui::{kit, type_scale};
use std::time::Instant;

const MENU: [&str; 4] = ["My rentals", "Rental shelf", "Return history", "Rental rules"];
const RULES: [&str; 7] = [
    "Offers per system",
    "Active rentals",
    "Rentals per visit",
    "Days per cycle",
    "Same genre per system",
    "Same series per system",
    "Cycles after dropping",
];
const OUTCOMES: [(Outcome, &str); 3] = [
    (Outcome::Completed, "Completed"),
    (Outcome::Abandoned, "Abandoned"),
    (Outcome::Unfinished, "Unfinished"),
];

#[derive(Clone, Copy, PartialEq)]
enum Desk {
    Menu,
    Loans,
    Systems,
    Stock,
    Returns,
    Rules,
    Return,
}

pub(crate) struct Visit {
    store: Store,
    draft: Rules,
    systems: Vec<String>,
    desk: Desk,
    sel: usize,
    system: usize,
    loan: usize,
    rented: u16,
    offers: Vec<usize>,
}

impl Visit {
    pub(super) fn mark(&self) -> (u8, usize, usize, usize, usize) {
        (11, self.sel, self.desk as usize, self.system, self.store.loans.len())
    }

    fn count(&self) -> usize {
        match self.desk {
            Desk::Menu => MENU.len(),
            Desk::Loans => self.store.loans.len(),
            Desk::Systems => self.systems.len(),
            Desk::Stock => self.offers.len(),
            Desk::Returns => self.store.history.len(),
            Desk::Rules => RULES.len() + self.systems.len(),
            Desk::Return => OUTCOMES.len(),
        }
    }

    fn show(&mut self, desk: Desk, row: usize) {
        self.desk = desk;
        if desk == Desk::Stock {
            self.offers = self
                .store
                .stock
                .iter()
                .enumerate()
                .filter(|(_, g)| self.systems.get(self.system) == Some(&g.system))
                .map(|(i, _)| i)
                .collect();
        }
        self.sel = row.min(self.count().saturating_sub(1));
    }

    fn adjust(&mut self, up: bool) {
        let r = &mut self.draft;
        let value = match self.sel {
            0 => &mut r.offers,
            1 => &mut r.active,
            2 => &mut r.visit,
            3 => &mut r.days,
            4 => &mut r.genre,
            5 => &mut r.series,
            6 => &mut r.cooldown,
            i => {
                let Some(id) = self.systems.get(i - RULES.len()) else { return };
                let current = r.per_system.get(id).copied().unwrap_or(0);
                if !up && current <= 1 {
                    r.per_system.remove(id);
                    return;
                }
                r.per_system.entry(id.clone()).or_insert(0)
            }
        };
        *value = if up { value.saturating_add(1) } else { value.saturating_sub(1) };
        r.normalize();
    }
}

fn day(now: u64) -> i64 {
    pocket_ui::play_history::local_day(now, pocket_ui::appearance::utc_offset_now(now as i64))
}

impl App {
    pub(super) fn rentals_available(&self) -> bool {
        !self.kids_live() && self.systems.iter().any(|s| !s.games.is_empty())
    }

    // The catalog already groups regional versions, and contains local genre and series data.
    // At most one system's pool lives alongside the index at any time.
    fn rental_draw(&self, store: &mut Store, today: i64) -> bool {
        let Some(ix) = self.curator.index.as_ref() else { return false };
        if !store.begin_cycle(today) {
            return false;
        }
        for sys in &self.systems {
            if !pocket_ui::shelf::recent_shown(&sys.name, &self.hidden) {
                continue;
            }
            let games = sys.games.iter().filter_map(|g| {
                if self.library.is_hidden(&g.path) || g.path.to_str().is_none() {
                    return None;
                }
                let i = ix.find(&g.path)?;
                let f = ix.game(i);
                let id = match &f.work {
                    Some(work) => format!("{}:work:{work}", sys.name),
                    None => {
                        let stem = g.path.file_stem()?.to_str()?;
                        let title = pocket_ui::library::display_name(stem);
                        format!("{}:title:{}", sys.name, title.to_lowercase())
                    }
                };
                let genre = f
                    .terms
                    .iter()
                    .find(|t| t.axis == Some(Axis::Family))
                    .map(|t| t.key.as_str())
                    .or_else(|| f.genres.first().map(String::as_str));
                Some(Candidate {
                    game: Game {
                        id,
                        name: g.name.clone(),
                        path: g.path.clone(),
                        system: sys.name.clone(),
                    },
                    preferred: ix.preferred(i) == i,
                    genre,
                    series: f.series.first().map(String::as_str),
                })
            });
            store.draw(&sys.name, games);
        }
        true
    }

    fn rental_item(&self, g: &Game) -> Option<Item> {
        if self.library.is_hidden(&g.path) || !pocket_ui::shelf::recent_shown(&g.system, &self.hidden) {
            return None;
        }
        self.curator_item(self.curator.index.as_ref()?.find(&g.path)?)
    }

    pub(super) fn open_rentals(&mut self) {
        if self.kids_live() {
            return;
        }
        if !self.curator_catalog_ready() {
            return self.warn("Getting ready…");
        }
        let Ok(mut store) = Store::load(&self.data_dir) else {
            return self.warn("Cannot read rental records. Check the card.");
        };
        let systems = self
            .systems
            .iter()
            .filter(|s| pocket_ui::shelf::recent_shown(&s.name, &self.hidden) && s.games.iter().any(|g| !self.library.is_hidden(&g.path)))
            .map(|s| s.name.clone())
            .collect();
        if self.rental_draw(&mut store, day(pocket_ui::recents::now_secs())) && store.save(&self.data_dir).is_err() {
            return self.warn("Cannot save rentals. Check the card.");
        }
        self.curator.page = Some(Page::Rentals(Box::new(Visit {
            draft: store.rules.clone(),
            store,
            systems,
            desk: Desk::Menu,
            sel: 0,
            system: 0,
            loan: 0,
            rented: 0,
            offers: Vec::new(),
        })));
    }

    pub(super) fn rental_input(&mut self, mut p: Box<Visit>, b: Button) -> Option<Page> {
        use Desk::*;
        let n = p.count();
        let now = pocket_ui::recents::now_secs();
        let today = day(now);
        let mut save = false;
        let mut message = None;
        if !self.curator_catalog_ready() || self.kids_live() {
            return None;
        }
        if self.rental_draw(&mut p.store, today) {
            save = true;
            p.show(Menu, 1);
            message = Some("New rental shelf");
        } else {
            match b {
                CANCEL | Button::Back => match p.desk {
                    Menu => return None,
                    Loans => p.show(Menu, 0),
                    Systems => p.show(Menu, 1),
                    Stock => p.show(Systems, p.system),
                    Returns => p.show(Menu, 2),
                    Rules => p.show(Menu, 3),
                    Return => p.show(Loans, p.loan),
                },
                Button::Down if n > 0 => p.sel = (p.sel + 1) % n,
                Button::Up if n > 0 => p.sel = (p.sel + n - 1) % n,
                Button::Left | Button::Right if p.desk == Rules => p.adjust(b == Button::Right),
                Button::L1 | Button::R1 | Button::Left | Button::Right if p.desk == Stock && !p.systems.is_empty() => {
                    let len = p.systems.len();
                    p.system = (p.system + if matches!(b, Button::Right | Button::R1) { 1 } else { len - 1 }) % len;
                    p.show(Stock, 0);
                }
                Button::North if p.desk == Loans && n > 0 => {
                    p.loan = p.sel;
                    p.show(Return, 2);
                }
                CONFIRM if n > 0 => match p.desk {
                    Menu => match p.sel {
                        0 => p.show(Loans, 0),
                        1 => {
                            p.rented = 0;
                            p.show(Systems, p.system);
                        }
                        2 => p.show(Returns, 0),
                        _ => {
                            p.draft = p.store.rules.clone();
                            p.show(Rules, 0);
                        }
                    },
                    Systems => {
                        p.system = p.sel;
                        p.show(Stock, 0);
                    }
                    Stock => {
                        let g = &p.store.stock[p.offers[p.sel]];
                        if self.rental_item(g).is_none() {
                            self.warn("Unavailable");
                        } else {
                            let id = g.id.clone();
                            match p.store.rent(&id, p.rented, now) {
                                Ok(()) => {
                                    p.rented += 1;
                                    save = true;
                                    message = Some("Added to my rentals");
                                    p.show(Stock, p.sel);
                                }
                                Err(reason) => self.warn(reason),
                            }
                        }
                    }
                    Loans => {
                        let g = &p.store.loans[p.sel].game;
                        if self.rental_item(g).is_some() {
                            self.launch(g.system.clone(), g.name.clone(), g.path.clone());
                            return None;
                        }
                        self.warn("Unavailable");
                    }
                    Return => {
                        p.store.give_back(p.loan, OUTCOMES[p.sel].0, now);
                        p.show(Loans, p.loan);
                        save = true;
                        message = Some("Game returned");
                    }
                    Returns => {
                        let entry = &p.store.history[n - p.sel - 1];
                        if entry.outcome == Outcome::Completed {
                            let id = entry.loan.game.id.clone();
                            p.store.toggle_replay(&id);
                            save = true;
                        }
                    }
                    Rules => {
                        if p.store.configure(p.draft.clone(), today) {
                            self.rental_draw(&mut p.store, today);
                        }
                        p.show(Menu, 3);
                        save = true;
                        message = Some("Rules saved");
                    }
                },
                _ => {}
            }
        }
        if save && p.store.save(&self.data_dir).is_err() {
            self.warn("Cannot save rentals. Check the card.");
            return None;
        }
        if let Some(msg) = message {
            self.toast = Some((tr(msg), Instant::now()));
        }
        Some(Page::Rentals(p))
    }
}

impl App {
    pub(super) fn paint_rentals(&mut self, c: &mut Canvas, p: &Visit) {
        use Desk::*;
        let store = &p.store;
        let n = p.count();
        let title = match p.desk {
            Menu => "Video club".into(),
            Loans => MENU[0].into(),
            Systems => MENU[1].into(),
            Stock => system_short(&self.systems, &p.systems[p.system]),
            Returns => MENU[2].into(),
            Rules => MENU[3].into(),
            Return => "Return game".into(),
        };
        let mut hints = vec![("B", "Back")];
        let subtitle = match p.desk {
            Menu | Systems => {
                hints.push(("A", "Open"));
                let days = i64::from(store.rules.days);
                let left = days - day(pocket_ui::recents::now_secs()).rem_euclid(days);
                if left == 1 {
                    "Next rotation tomorrow".into()
                } else {
                    format!("Next rotation in {left} days")
                }
            }
            Loans => {
                if n != 0 {
                    hints.extend([("X", "Return game"), ("A", "Play")]);
                }
                format!("Active rentals: {n}/{}", store.rules.active)
            }
            Stock => {
                hints.push(("< >", "System"));
                if n != 0 {
                    hints.push(("A", "Rent"));
                }
                format!("This visit: {}/{}", p.rented, store.rules.visit)
            }
            Returns => {
                if n > 0 && store.history[n - p.sel - 1].outcome == Outcome::Completed {
                    hints.push(("A", "Toggle replay"));
                }
                "Newest first".into()
            }
            Rules => {
                hints.extend([("< >", "Change"), ("A", "Save")]);
                match p.sel {
                    0 => "1 – 25".into(),
                    3 => "1 – 365".into(),
                    6 => "0 – 52".into(),
                    1 | 2 | 4 | 5 => "1 – 10".into(),
                    _ => "Offers per system".into(),
                }
            }
            Return => {
                hints.push(("A", "Return game"));
                store.loans[p.loan].game.name.clone()
            }
        };
        c.clear(pal().void);
        self.sheet_header(c, &title);
        let left = NU_PAD + NU_BTN_PAD;
        let width = c.w - 2 * left;
        let top = kit::header_bottom(c.h) + type_scale::line(30, 25);
        let sub = self.text.fit(Face::Body, 30, &subtitle, width - 130);
        self.text.draw(c, Face::Body, 30, left, top - 20, pal().dust, &sub);
        if n != 0 {
            self.text
                .draw_right(c, Face::Body, 28, c.w - left, top - 20, pal().dust, &format!("{}/{}", p.sel + 1, n));
        }
        let games = matches!(p.desk, Loans | Stock | Returns);
        let pitch = if games {
            type_scale::line(36, 12) + type_scale::line(27, 20)
        } else {
            kit::row() + 6
        };
        let visible = ((kit::hint_bar_top(c.h) - top - 10) / pitch).max(1) as usize;
        let first = window_start(p.sel, visible, n);
        for i in first..(first + visible).min(n) {
            let (name, value, game) = match p.desk {
                Menu => {
                    let value = match i {
                        0 => format!("{}/{}", store.loans.len(), store.rules.active),
                        1 => store.stock.len().to_string(),
                        2 => store.history.len().to_string(),
                        _ => String::new(),
                    };
                    (MENU[i].to_string(), value, None)
                }
                Systems => {
                    let sys = &p.systems[i];
                    let count = store.stock.iter().filter(|g| g.system == *sys).count();
                    (system_short(&self.systems, sys), count.to_string(), None)
                }
                Stock | Loans => {
                    let g = if p.desk == Stock { &store.stock[p.offers[i]] } else { &store.loans[i].game };
                    let meta = if p.desk == Loans {
                        pocket_ui::recents::when(store.loans[i].since)
                    } else {
                        tr("Rent")
                    };
                    (g.name.clone(), format!("{} · {meta}", system_short(&self.systems, &g.system)), Some(g))
                }
                Returns => {
                    let entry = &store.history[n - i - 1];
                    let g = &entry.loan.game;
                    let label = match entry.outcome {
                        Outcome::Completed if store.replay(&g.id) == Some(true) => "Replay enabled",
                        Outcome::Completed => "Completed",
                        Outcome::Abandoned => "Abandoned",
                        Outcome::Unfinished => "Unfinished",
                    };
                    let date = pocket_ui::play_history::iso(day(entry.at));
                    (
                        g.name.clone(),
                        format!("{} · {} · {date}", system_short(&self.systems, &g.system), tr(label)),
                        Some(g),
                    )
                }
                Return => (OUTCOMES[i].1.to_string(), String::new(), None),
                Rules => {
                    let r = &p.draft;
                    if let Some(label) = RULES.get(i) {
                        let v = [r.offers, r.active, r.visit, r.days, r.genre, r.series, r.cooldown][i];
                        (label.to_string(), v.to_string(), None)
                    } else {
                        let sys = &p.systems[i - RULES.len()];
                        let v = r.per_system.get(sys).map_or_else(|| tr("Default"), u16::to_string);
                        (system_short(&self.systems, sys), v, None)
                    }
                }
            };
            let y = top + (i - first) as i32 * pitch;
            let h = pitch - 6;
            let selected = i == p.sel;
            let fg = if selected { pal().ink } else { pal().chalk };
            let dim = if selected { pal().label_dust } else { pal().dust };
            let w = c.w - 2 * NU_PAD;
            kit::shelf_row(c, NU_PAD, y, w, h, selected);
            self.hits.row(Area::new(NU_PAD, y, w, h), i);
            if let Some(g) = game {
                c.rect(NU_PAD, y, 10, h, stripe(&g.system));
                let item = self.rental_item(g);
                if let Some(pic) = item.and_then(|it| self.cover(it, 86, h - 8)) {
                    let (pw, ph) = (pic.w as i32, pic.h as i32);
                    c.blit_scaled(&pic, left + (86 - pw) / 2, y + (h - ph) / 2, pw, ph);
                } else {
                    pocket_ui::retro::pill(c, left + 18, y + 10, 50, h - 20, 5, stripe(&g.system));
                }
                let x = left + 108;
                let tw = width - 108;
                let name = self.text.fit_name(Face::Title, 36, &name, tw);
                let detail = if item.is_none() { "Unavailable" } else { &value };
                let detail = self.text.fit(Face::Body, 27, detail, tw);
                let base = y + type_scale::line(36, 0);
                self.text.draw_name(c, Face::Title, 36, x, base, fg, &name);
                self.text.draw(c, Face::Body, 27, x, base + type_scale::line(27, 7), dim, &detail);
            } else {
                let base = y + h / 2 + type_scale::mid(34);
                let room = width - self.text.width(Face::Body, 32, &value) - 24;
                let label = self.text.fit(Face::Body, 34, &name, room);
                self.text.draw(c, Face::Body, 34, left, base, fg, &label);
                self.text.draw_right(c, Face::Body, 32, c.w - left, base, dim, &value);
            }
        }
        if n == 0 {
            let empty = match p.desk {
                Loans => "No active rentals",
                Returns => "No returns yet",
                _ => "No games available this cycle",
            };
            self.centered(c, NU_PAD, top, c.w - 2 * NU_PAD, pitch, empty);
        }
        kit::scrollbar(c, top, visible as i32 * pitch, first, visible, n);
        self.hits.list(p.sel, n, 0.0, pitch as f32);
        self.nu_hints(c, &hints);
    }
}
