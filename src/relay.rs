//! Relay: what one is and the switch that turns this computer's node into one, the dialogs that turn it on and off,
//! what its bond holds, and the wallet's other bonds. The bond is this wallet's: posted from its private balance and
//! owned by an address that comes from its words, so the node holds no coins and no secret of the wallet's.

use crate::settings::rule;
use crate::{App, Chain, Message, Secret, cap, icon, line, node, note, off, soon, style, wallet, word, words::said};
use iced::widget::{button, checkbox, column, container, row, space, text, text_input, toggler};
use iced::{Alignment, Element, Length, Task};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The seconds a block of the public test network takes, which a bond's end is dated by.
const BLOCK: u64 = 60;

/// The blocks a bond is locked for on the public test network (`money::TERM`: 26 periods, there of 388 blocks).
const TERM: u64 = 26 * 388;

/// The wallet's calls a relay needs; without all of them the screen is not shown.
pub const CALLS: [&str; 6] = ["relay-state", "relay-mine", "reach", "relay-owners", "relay-bond", "relay-end"];

/// The relay as the app last knew it.
#[derive(Default)]
pub struct Relay {
    /// This computer's node's name, which a relay is registered by, once read.
    pub name: Option<String>,
    /// What the chain has of it, once read.
    pub seen: Option<wallet::Relayed>,
    /// The wallet's live bonds, this computer's among them.
    pub bonds: Vec<wallet::Bond>,
    /// This computer's address as nodes on the internet see it and whether they reached it there; the wallet's
    /// error code while none could say.
    pub reach: Option<Result<(String, bool), String>>,
    /// The dialog open.
    pub asking: Option<Ask>,
    /// Whether the box is ticked that says everyone can see this computer's address; asked anew each time.
    pub agreed: bool,
    /// Whether the parts of the relay's state show.
    pub details: bool,
    /// A bond posted or ended is under way.
    pub busy: bool,
    /// Reach checks under way. Each holds the node's port open to every network while this computer is no relay, so
    /// a relay turned on meanwhile would find its port taken.
    pub checking: Arc<AtomicUsize>,
    /// An address of this wallet's free to own a bond, which a relay on another machine signs its word for.
    pub owner: Option<String>,
}

/// What a relay's dialog asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Turn this computer's relay on.
    On,
    /// End the bond of the relay of this name: this computer's turns its relay off too.
    Off(String),
    /// Post the bond of a relay on another machine, from the word it signed for one of this wallet's addresses.
    Elsewhere,
}

impl Relay {
    /// The place others reach this computer at, once nodes on the internet did.
    pub fn place(&self) -> Option<&str> {
        match &self.reach {
            Some(Ok((place, true))) => Some(place),
            _ => None,
        }
    }

    /// Whether the bond of the relay `name` comes back at its term's end, so ending it asks nothing.
    pub fn leaving(&self, name: &str) -> bool {
        let here = self.name.as_deref() == Some(name) && self.seen.as_ref().is_some_and(|seen| seen.leaving);
        here || self.bonds.iter().any(|bond| bond.name == name && bond.leaving)
    }
}

/// What a refusal says in a dialog: a wrong passphrase as Locked says it.
fn said_of(refusal: wallet::Refusal) -> String {
    if refusal.code == "passphrase" { word("locked.wrong").to_owned() } else { refusal.message }
}

/// The date `seconds` after 1 January 1970, as "13 June 2027".
pub fn date(seconds: u64) -> String {
    // Days since 1 March of the year 0, in eras of 400 years: a year from March ends with the day a leap year adds.
    let days = seconds / 86_400 + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (year, month) = (era * 400 + year + u64::from(month >= 10), (month + 2) % 12);
    let name = word("date.months").split(' ').nth(usize::try_from(month).unwrap_or(0)).unwrap_or_default();
    format!("{day} {name} {year}")
}

impl App {
    /// When block `at` comes about, a wait if within two days, else a date; `None` while the chain is not read.
    fn dated(&self, at: u64) -> Option<String> {
        let Chain::Read(height) = self.chain else { return None };
        let wait = at.saturating_sub(height).saturating_mul(BLOCK);
        if wait < 2 * 86_400 {
            return Some(said("relay.from_now", &[("wait", &soon(wait))]));
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
        Some(date(now.saturating_add(wait)))
    }

    /// An amount of the relay's, hidden where amounts are.
    fn nlz(&self, units: u64) -> String {
        format!("{} {}", self.amount(wallet::coins(units)), word("unit.nlz"))
    }

    /// The bond asked for now, and the date one posted now is locked until.
    fn asked_bond(&self) -> (String, String) {
        let unknown = || "\u{2026}".to_owned();
        let bond = self.relay.seen.as_ref().map_or_else(unknown, |seen| self.nlz(seen.in_force));
        let Chain::Read(height) = self.chain else { return (bond, unknown()) };
        (bond, self.dated(height.saturating_add(TERM)).unwrap_or_else(unknown))
    }

    /// What a relay's message does; `None` for one it leaves to `step`.
    pub fn relay_step(&mut self, message: &Message) -> Option<Task<Message>> {
        match message {
            Message::Relayed(name, seen, bonds) => {
                (self.relay.name, self.relay.seen, self.relay.bonds) = (name.clone(), seen.clone(), bonds.clone());
            }
            Message::Reached(reach) => self.relay.reach = Some(reach.clone()),
            Message::RelayReach => {
                self.relay.reach = None;
                return Some(self.reach());
            }
            Message::RelayGo => return Some(self.relay_go()),
            Message::RelayAsk(ask) => {
                self.clear();
                (self.relay.asking, self.relay.agreed) = (ask.clone(), false);
                // Asked anew each time: an address a bond was posted for is no longer free.
                if *ask == Some(Ask::Elsewhere) {
                    self.relay.owner = None;
                    return Some(self.owner());
                }
            }
            Message::Owner(owner) => self.relay.owner = Some(owner.clone()),
            Message::RelayFailed(error) => self.error = Some(error.clone()),
            Message::RelayAgreed(agreed) => self.relay.agreed = *agreed,
            Message::RelayDetails(shown) => self.relay.details = *shown,
            _ => return None,
        }
        Some(Task::none())
    }

    /// This computer's node's name, what the chain has of its relay, and the wallet's bonds, read.
    pub fn relay_read(&self) -> Task<Message> {
        let (Some(service), folder) = (self.service.clone(), self.folder.clone()) else { return Task::none() };
        Task::perform(
            off(move || {
                let name = node::name(&folder);
                let seen = name.as_ref().and_then(|name| wallet::relayed(&service, name).ok());
                (name, seen, wallet::bonds(&service).unwrap_or_default())
            }),
            |(name, seen, bonds)| Message::Relayed(name, seen, bonds),
        )
    }

    /// An address of this wallet's free to own a bond, asked for the relay on another machine to sign.
    fn owner(&self) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        let owner = off(move || wallet::owner(&service).map_err(said_of));
        Task::perform(owner, |owner| owner.map_or_else(Message::RelayFailed, Message::Owner))
    }

    /// Whether others reach this computer's node, asked of nodes on the internet: only while one runs, and not
    /// while a bond is posted, when the node is about to start again as a relay at that port.
    pub fn reach(&self) -> Task<Message> {
        let Some(service) = self.service.clone().filter(|_| self.runs() && !self.relay.busy) else {
            return Task::none();
        };
        let (port, relaying, checking) = (self.port(), self.relaying(), Arc::clone(&self.relay.checking));
        checking.fetch_add(1, Ordering::Relaxed);
        let reached = off(move || {
            // An unlisted node takes connections on this computer alone, so for the check the port is opened to
            // every network, as a relay's is. A relay's node holds it itself and answers, so what passes is the
            // node let through this computer's firewall, not this program.
            let opened = if relaying { None } else { open(port) };
            let reached = wallet::reach(&service, port).map_err(|refusal| refusal.code);
            if let Some((done, accepting)) = opened {
                done.store(true, Ordering::Relaxed);
                let _ = accepting.join();
            }
            checking.fetch_sub(1, Ordering::Relaxed);
            reached
        });
        Task::perform(reached, Message::Reached)
    }

    /// The dialog's yes: the bond posted, this wallet's, with a word the node signs for one of its addresses just
    /// before, and the node made a relay at the place others reached; or a bond ended, and this computer's node no
    /// longer a relay if it was this computer's.
    pub fn relay_go(&mut self) -> Task<Message> {
        let (Some(ask), Some(service)) = (self.relay.asking.clone(), self.service.clone()) else { return Task::none() };
        let (folder, passphrase) = (self.folder.clone(), self.fields[3].clone());
        let here = matches!(&ask, Ask::Off(name) if self.relay.name.as_ref() == Some(name));
        let leaving = matches!(&ask, Ask::Off(name) if self.relay.leaving(name));
        let done: Box<dyn FnOnce() -> Result<(), String> + Send> = match ask.clone() {
            Ask::On => {
                let (Some(place), Some(seen)) = (self.relay.place().map(str::to_owned), self.relay.seen.as_ref())
                else {
                    return Task::none();
                };
                if !self.turns_on() {
                    return Task::none();
                }
                let amount = seen.in_force;
                Box::new(move || {
                    let owner = wallet::owner(&service).map_err(said_of)?;
                    let word = node::word(&folder, &owner)?;
                    wallet::bond(&service, &passphrase, &word, amount).map_err(said_of)?;
                    node::relay(&folder, Some(&place))
                })
            }
            Ask::Elsewhere => {
                let (Some(seen), word) = (self.relay.seen.as_ref(), self.fields[4].0.trim().to_owned()) else {
                    return Task::none();
                };
                let amount = seen.in_force;
                Box::new(move || wallet::bond(&service, &passphrase, &word, amount).map_err(said_of))
            }
            Ask::Off(name) => Box::new(move || {
                if !leaving {
                    wallet::end(&service, &passphrase, &name).map_err(said_of)?;
                }
                if here { node::relay(&folder, None) } else { Ok(()) }
            }),
        };
        self.relay.busy = true;
        Task::perform(off(done), move |done| Message::RelayDone(ask.clone(), done))
    }

    /// A bond posted or ended: the node started again if this computer's relay was turned on or off, though the
    /// wallet locked since, and the screen read again; or why not, in the dialog.
    pub fn relay_done(&mut self, ask: &Ask, done: Result<(), String>, late: bool) -> Task<Message> {
        self.relay.busy = false;
        let here = *ask == Ask::On || matches!(ask, Ask::Off(name) if self.relay.name.as_ref() == Some(name));
        let again = if done.is_ok() && here { self.again() } else { Task::none() };
        if late {
            return again;
        }
        match done {
            Ok(()) => {
                self.clear();
                (self.relay.asking, self.relay.agreed) = (None, false);
                Task::batch([again, self.relay_read()])
            }
            Err(error) => {
                self.error = Some(error);
                again
            }
        }
    }

    /// Whether the wallet program can do all a relay needs.
    pub fn relays(&self) -> bool {
        CALLS.iter().all(|call| self.can(call))
    }

    /// Whether this computer's node is a relay, from its next start if not yet.
    fn relaying(&self) -> bool {
        crate::node::relays(&self.folder).is_some()
    }

    /// Whether a relay can be turned on here, a line each: the private balance has the bond, the node runs, and
    /// others reach this computer.
    fn ready_for(&self) -> [bool; 3] {
        let private = self.balances.as_ref().and_then(|(private, _)| wallet::units(private));
        let bond = self.relay.seen.as_ref().map(|seen| seen.in_force);
        let funds = private.zip(bond).is_some_and(|(private, bond)| private > bond);
        [funds, self.runs(), self.relay.place().is_some()]
    }

    /// Whether this computer's relay can be turned on now: it has all it needs, and no reach check holds its port.
    pub fn turns_on(&self) -> bool {
        self.ready_for() == [true; 3] && self.relay.checking.load(Ordering::Relaxed) == 0
    }

    /// Its state in a line, under the title, and whether it warns.
    fn relay_state(&self) -> (String, bool) {
        let seen = self.relay.seen.as_ref();
        let posted = seen.is_some_and(|seen| seen.bond > 0);
        let until = seen.and_then(|seen| seen.until).and_then(|until| self.dated(until));
        match (self.relaying(), posted) {
            (false, true) => (said("relay.off.locked", &[("date", &until.unwrap_or_default())]), false),
            (false, false) => (word("relay.is_off.text").to_owned(), false),
            (true, false) => (word("relay.waiting").to_owned(), false),
            (true, true) if matches!(self.relay.reach, Some(Ok((_, false)))) => {
                (word("relay.unreached").to_owned(), true)
            }
            (true, true) => (word("relay.on").to_owned(), false),
        }
    }

    /// Relay: what one is and its switch, and beside it what it needs or, once on, what it holds; then the wallet's
    /// bonds of other relays.
    pub fn relay(&self) -> Element<'_, Message> {
        let on = self.relaying();
        let ready = self.turns_on();
        let off = self.relay.name.clone().map(Ask::Off);
        let asks = !self.relay.busy && if on { off.is_some() } else { ready };
        let turned = move |turned: bool| Message::RelayAsk(if turned { Some(Ask::On) } else { off.clone() });
        let switch = toggler(on).size(22).style(style::switch).on_toggle_maybe(asks.then_some(turned));
        let (state, warned) = self.relay_state();
        let state = text(state).size(13).color(if warned { style::now().warn } else { style::now().muted });
        let title = text(word(if on { "relay.is_on" } else { "relay.is_off" }));
        let about = column![
            row![
                column![title.size(17).font(style::BOLD).color(style::now().head), state]
                    .spacing(4)
                    .width(Length::Fill),
                switch
            ]
            .spacing(24)
            .align_y(Alignment::Center),
            rule(),
            self.relay_points(),
        ]
        .spacing(20);
        let beside = if on { self.relay_holds() } else { self.relay_ready() };
        let card = |inside| container(inside).style(style::card).padding(24).width(Length::Fill);
        let side = column![card(beside), card(self.elsewhere())]
            .push(self.others().map(card))
            .spacing(24)
            .width(Length::FillPortion(2));
        row![container(about).style(style::card).padding(24).width(Length::FillPortion(3)), side].spacing(24).into()
    }

    /// What being a relay means: the bond, the pay, and a computer that stays on.
    fn relay_points(&self) -> Element<'_, Message> {
        let point = |drawn: &'static str, title: String, line: &'static str| {
            let ground = container(icon(drawn, 18.0, style::now().muted))
                .style(style::block(style::now().field, 12.0))
                .center_x(40)
                .center_y(40);
            row![ground, column![text(title).color(style::now().head), note(word(line))].spacing(2)]
                .spacing(16)
                .align_y(Alignment::Center)
        };
        // Once posted, the bond it has; until then the one it would post.
        let bond = self.relay.seen.as_ref().filter(|seen| seen.bond > 0).map(|seen| self.nlz(seen.bond));
        let bond = bond.or_else(|| self.relay.seen.as_ref().map(|seen| self.nlz(seen.in_force)));
        // Until the wallet has said the bond, the line names no amount.
        let locks =
            bond.map_or_else(|| word("relay.bond.some").to_owned(), |bond| said("relay.bond", &[("bond", &bond)]));
        column![
            point("lock", locks, "relay.held"),
            point("pick", word("relay.pay").to_owned(), "relay.pay.text"),
            point("power", word("relay.on_line").to_owned(), "relay.on_line.text"),
        ]
        .spacing(20)
        .into()
    }

    /// What a relay needs, each ticked or crossed as it stands, and what to do where others cannot reach it.
    fn relay_ready(&self) -> Element<'_, Message> {
        let [funds, runs, reached] = self.ready_for();
        let need = |met: bool, name: &'static str| {
            let (drawn, colour) = if met { ("check", style::now().green) } else { ("x", style::now().warn) };
            row![icon(drawn, 18.0, colour), text(word(name))].spacing(12).align_y(Alignment::Center)
        };
        let advice = match &self.relay.reach {
            _ if !runs || reached => None,
            None => Some(word("relay.ready.checking").to_owned()),
            Some(Err(_)) => Some(word("relay.ready.nodes").to_owned()),
            Some(Ok(_)) => Some(said("relay.ready.forward", &[("port", &self.port().to_string())])),
        };
        let again = button(text(word("relay.ready.again")).size(13))
            .style(style::inside)
            .padding([8, 14])
            .on_press_maybe(self.relay.reach.is_some().then_some(Message::RelayReach));
        column![
            cap("relay.ready"),
            need(funds, "relay.ready.balance"),
            need(runs, "relay.ready.node"),
            need(reached, "relay.ready.reach"),
        ]
        .push(advice.map(|advice| note(&advice)))
        .push((runs && !reached).then_some(again))
        .spacing(14)
        .into()
    }

    /// What the relay holds: its bond, and under Details until when, its place, its next pay and its checks.
    fn relay_holds(&self) -> Element<'_, Message> {
        let Some(seen) = &self.relay.seen else { return note(word("relay.reading")) };
        let all = text(self.nlz(seen.bond)).size(28).color(style::now().head);
        let shown = self.relay.details;
        let more = button(text(word(if shown { "relay.details.hide" } else { "relay.details" })).size(13))
            .style(style::inside)
            .padding([8, 14])
            .on_press(Message::RelayDetails(!shown));
        let until = seen.until.and_then(|until| self.dated(until));
        let pay = seen.pay_at.and_then(|at| self.dated(at));
        let checks = said("relay.checks.of", &[("n", &seen.passed.to_string()), ("all", &seen.judged.to_string())]);
        let place = crate::node::relays(&self.folder);
        let parts = shown.then(|| {
            column![]
                .push(until.map(|until| line("relay.until", until)))
                .push(place.map(|place| line("relay.place", place)))
                .push(pay.map(|pay| line("relay.next_pay", pay)))
                .push(line("relay.checks", checks))
                .spacing(14)
        });
        column![cap("relay.amount"), all, more].push(parts).spacing(16).into()
    }

    /// A relay on another machine, a server's say, bonded from this wallet.
    fn elsewhere(&self) -> Element<'_, Message> {
        let [funds, ..] = self.ready_for();
        let go = button(text(word("relay.elsewhere.go")).size(13))
            .style(style::inside)
            .padding([8, 14])
            .on_press_maybe((funds && !self.relay.busy).then_some(Message::RelayAsk(Some(Ask::Elsewhere))));
        let about = column![text(word("relay.elsewhere")).color(style::now().head), note(word("relay.elsewhere.text"))];
        row![about.spacing(2).width(Length::Fill), go].spacing(12).align_y(Alignment::Center).into()
    }

    /// The wallet's bonds of relays other than this computer's, with what comes of each and a way to end one that
    /// renews; `None` with none.
    fn others(&self) -> Option<Element<'_, Message>> {
        let here = self.relay.name.as_deref();
        let others: Vec<_> = self.relay.bonds.iter().filter(|bond| Some(bond.name.as_str()) != here).collect();
        if others.is_empty() {
            return None;
        }
        let bonds = others.into_iter().map(|bond| {
            let date = self.dated(bond.until).unwrap_or_default();
            let comes = said(if bond.leaving { "relay.mine.back" } else { "relay.mine.renews" }, &[("date", &date)]);
            let ends = !bond.leaving && !self.relay.busy;
            let end = button(text(word("relay.mine.end")).size(13))
                .style(style::inside)
                .padding([8, 14])
                .on_press_maybe(ends.then(|| Message::RelayAsk(Some(Ask::Off(bond.name.clone())))));
            let name = bond.name.get(..12).unwrap_or(&bond.name);
            let about = column![text(self.nlz(bond.holds)).color(style::now().head)]
                .push(note(&format!("{name}\u{2026} \u{b7} {comes}")))
                .spacing(2)
                .width(Length::Fill);
            row![about].push((!bond.leaving).then_some(end)).spacing(12).align_y(Alignment::Center).into()
        });
        Some(column![cap("relay.mine")].extend(bonds).spacing(14).into())
    }

    /// The dialog a relay's switch or a bond's End opens: what turning on locks and shows, or what ending does.
    pub fn relay_asking(&self, ask: &Ask) -> Element<'_, Message> {
        let close = button(icon("x", 18.0, style::now().ink))
            .style(style::inside)
            .width(40)
            .height(40)
            .padding(10)
            .on_press(Message::RelayAsk(None));
        let here = matches!(ask, Ask::Off(name) if self.relay.name.as_deref() == Some(name));
        let [title, no, yes] = match ask {
            Ask::On => ["relay.ask.title", "run.ask.no", "relay.ask.yes"],
            Ask::Off(_) if here => ["relay.end.title", "relay.end.no", "relay.end.yes"],
            Ask::Off(_) => ["relay.mine.title", "relay.end.no", "relay.mine.yes"],
            Ask::Elsewhere => ["relay.elsewhere.title", "run.ask.no", "relay.elsewhere.yes"],
        };
        let title = text(word(title)).size(20).font(style::BOLD).color(style::now().head).width(Length::Fill);
        let no = button(text(word(no))).style(style::tall).padding([14, 22]).on_press(Message::RelayAsk(None));
        let (bond, _) = self.asked_bond();
        let allowed = !self.relay.busy
            && match ask {
                Ask::On => self.relay.agreed && self.turns_on(),
                Ask::Elsewhere => !self.fields[4].0.trim().is_empty(),
                Ask::Off(_) => true,
            };
        let yes = button(text(said(yes, &[("bond", &bond)])).font(style::BOLD))
            .style(style::act)
            .padding([14, 24])
            .on_press_maybe(allowed.then_some(Message::RelayGo));
        let asks = match ask {
            Ask::On => self.relay_on(),
            Ask::Off(name) => self.relay_off(name, here),
            Ask::Elsewhere => self.relay_elsewhere(),
        };
        let dialog = column![row![title, close].align_y(Alignment::Center), asks]
            .push(self.error.clone().map(|error| text(error).color(style::now().warn)))
            .push(row![space().width(Length::Fill), no, yes].spacing(12))
            .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }

    /// What turning it on takes: the bond, from the private balance and until when, the passphrase, and the box that
    /// says this computer's address is shown to everyone.
    fn relay_on(&self) -> Element<'_, Message> {
        let (bond, back) = self.asked_bond();
        let place = self.relay.place().unwrap_or_default();
        let agreed = checkbox(self.relay.agreed)
            .label(said("relay.ask.seen", &[("place", place)]))
            .on_toggle(Message::RelayAgreed)
            .size(18)
            .spacing(12);
        column![
            line("relay.ask.lock", bond),
            line("relay.ask.from", word("balance.private").to_owned()),
            line("relay.until", back),
            note(word("relay.held")),
            self.secret("send.passphrase", 3, None),
            agreed,
        ]
        .spacing(16)
        .into()
    }

    /// What bonding a relay on another machine takes: the command that machine runs with this wallet's address, the
    /// word it prints, the bond and until when, and the passphrase.
    fn relay_elsewhere(&self) -> Element<'_, Message> {
        let (bond, back) = self.asked_bond();
        let command = self.relay.owner.as_ref().map(|owner| format!("node --word <folder> {owner}"));
        let shown = text(command.clone().unwrap_or_else(|| "\u{2026}".to_owned())).font(style::MONO).size(13);
        let copy = button(text(word("relay.elsewhere.copy")).size(13))
            .style(style::plain)
            .padding([6, 12])
            .on_press_maybe(command.map(Message::Copy));
        let run = container(row![shown.width(Length::Fill).wrapping(text::Wrapping::Glyph), copy].spacing(12))
            .style(style::block(style::now().field, 12.0))
            .padding([10, 14]);
        let pasted = text_input("", &self.fields[4].0)
            .on_input(|typed| Message::Typed(4, Secret(typed)))
            .style(style::field)
            .font(style::MONO)
            .size(13)
            .padding([12, 14]);
        column![
            column![cap("relay.elsewhere.run"), run].spacing(8),
            column![cap("relay.elsewhere.word"), pasted].spacing(8),
            line("relay.ask.lock", bond),
            line("relay.until", back),
            self.secret("send.passphrase", 3, None),
        ]
        .spacing(16)
        .into()
    }

    /// What ending a bond does: this computer's relay stops at once, and the bond comes back at its term's end. A bond
    /// already coming back asks for no passphrase.
    fn relay_off(&self, name: &str, here: bool) -> Element<'_, Message> {
        let until = self.relay.bonds.iter().find(|bond| bond.name == name).map(|bond| bond.until);
        let until = until.or_else(|| self.relay.seen.as_ref().and_then(|seen| seen.until).filter(|_| here));
        let back = until.and_then(|until| self.dated(until)).unwrap_or_else(|| "\u{2026}".to_owned());
        column![]
            .push(here.then(|| line("relay.end.pay", word("relay.end.pay.value").to_owned())))
            .push(line("relay.locked", said("relay.end.bond", &[("date", &back)])))
            .push((!self.relay.leaving(name)).then(|| self.secret("send.passphrase", 3, None)))
            .spacing(16)
            .into()
    }
}

/// The port opened to every network until the flag is set, each connection taken and closed: what a node on the
/// internet tries when asked whether it reaches this computer. `None` where the port cannot be opened so.
fn open(port: u16) -> Option<(Arc<AtomicBool>, std::thread::JoinHandle<()>)> {
    let listener = TcpListener::bind(("0.0.0.0", port)).ok()?;
    listener.set_nonblocking(true).ok()?;
    let done = Arc::new(AtomicBool::new(false));
    let until = Arc::clone(&done);
    let accepting = std::thread::spawn(move || {
        while !until.load(Ordering::Relaxed) {
            if listener.accept().is_err() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    });
    Some((done, accepting))
}

#[cfg(test)]
pub mod tests {
    use super::{Ask, Relay, date};
    use crate::wallet::{Bond, Relayed};

    /// This computer's node's name in the screens drawn.
    pub const HERE: &str = "9d8623d35a3aed44bb54378f34a5e84fc16ceae79493b3d0ecbbbc8ab75769e3";

    /// The relay the screen `name` is drawn with; whether this computer is one is its `relay` file's.
    pub fn drawn(name: &str) -> Relay {
        let on = name.starts_with("relay-on") || matches!(name, "relay-unreached" | "relay-turning-off");
        let bond = if on { 100_000_000 } else { 0 };
        let seen = Relayed {
            in_force: 100_000_000,
            bond,
            until: on.then_some(50_000),
            passed: 11,
            judged: 12,
            pay_at: Some(792),
            ..Relayed::default()
        };
        let place = "203.0.113.7:18445".to_owned();
        let reach = match name {
            "relay-unready" => Some(Err("nodes".to_owned())),
            "relay-unreached" => Some(Ok((place, false))),
            _ => Some(Ok((place, true))),
        };
        let other = "1f054ba6578664a6ce990f6e838b4fa08568ead6eefc97f11ed18c2242070029".to_owned();
        let asking = match name {
            "relay-turning-on" => Some(Ask::On),
            "relay-turning-off" => Some(Ask::Off(HERE.to_owned())),
            "relay-ending" => Some(Ask::Off(other.clone())),
            "relay-elsewhere" => Some(Ask::Elsewhere),
            _ => None,
        };
        let bonds = if matches!(name, "relay-ending" | "relay-on-details") {
            vec![Bond { name: other, holds: 100_000_000, until: 40_000, leaving: false }]
        } else {
            Vec::new()
        };
        let details = name == "relay-on-details";
        let owner = Some("tnlz1qv8m3c2kq0t7y4xw6p9d5r2e8u3j0a7s5f4g6h2k9l3z8x1c5v7b0n4m2q6w".to_owned());
        Relay {
            name: Some(HERE.to_owned()),
            seen: Some(seen),
            bonds,
            reach,
            asking,
            details,
            owner,
            ..Relay::default()
        }
    }

    /// The folder the screen `name` is drawn with: one holding the `relay` file where this computer is a relay.
    pub fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("null0z-relay-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        if drawn(name).seen.is_some_and(|seen| seen.bond > 0) {
            std::fs::write(folder.join("relay"), "203.0.113.7:18445").expect("written");
        }
        folder
    }

    #[test]
    fn a_date_is_the_calendars() {
        let days = [(0, "1 January 1970"), (11_016, "29 February 2000"), (11_017, "1 March 2000")];
        for (day, named) in days.into_iter().chain([(20_802, "15 December 2026"), (20_982, "13 June 2027")]) {
            assert_eq!(date(day * 86_400 + 86_399), named);
        }
    }

    #[test]
    fn a_port_opened_for_the_check_takes_a_connection_and_closes() {
        let port = std::net::TcpListener::bind(("0.0.0.0", 0)).unwrap().local_addr().unwrap().port();
        let (done, accepting) = super::open(port).unwrap();
        assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        accepting.join().unwrap();
        assert!(std::net::TcpListener::bind(("0.0.0.0", port)).is_ok());
    }
}
