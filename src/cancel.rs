//! Cancelling a public payment that still waits for a block. The wallet pays one of the payment's own coins back to
//! itself, so that of the two only one can be mined, and says of which payments that can be asked. The person presses
//! Cancel payment beside the payment in Activity and types the passphrase; Activity then says what came of it.

use crate::wallet::{Entry, Refusal, Secret, cancel, coins};
use crate::{App, Message, icon, labelled, line, note, off, style, word};
use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Element, Length, Task};
use std::sync::Arc;

/// The passphrase field's name, by which typing is sent to it.
const FIELD: &str = "cancel";

/// The dialog that asks whether to cancel a payment.
#[derive(Debug)]
pub struct Asking {
    entry: Entry,
    passphrase: Secret,
    /// Whether the wallet is at work on it: until it answers the dialog stays.
    busy: bool,
    /// Why the wallet did not cancel it when last asked.
    refused: Option<Refusal>,
}

impl Asking {
    /// What the wallet is asked with, the passphrase and the payment's ID: once, until it answers.
    fn begun(&mut self) -> Option<(Secret, String)> {
        if self.busy || self.passphrase.0.is_empty() {
            return None;
        }
        (self.busy, self.refused) = (true, None);
        Some((std::mem::take(&mut self.passphrase), self.entry.id.clone()))
    }
}

/// What the person did with the dialog, or what the wallet answered.
#[derive(Clone, Debug)]
pub enum Step {
    /// Cancel payment pressed beside the payment.
    Ask(Entry),
    /// The passphrase as typed.
    Typed(Secret),
    /// Yes; with `true`, sent to the node as it is and not by relays.
    Yes(bool),
    /// The wallet's answer.
    Answered(Result<(), Refusal>),
    /// No.
    Close,
}

/// What a refusal means to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Passphrase,
    /// The payment is mined, or gone: nothing is left to cancel.
    Over,
    /// Too few relays were found.
    Relays,
    /// Relays were there, and none took it.
    Untaken,
    Other,
}

impl Why {
    pub fn of(refusal: &Refusal) -> Self {
        match (refusal.code.as_str(), refusal.message.as_str()) {
            ("passphrase", _) => Self::Passphrase,
            ("relays", why) if why.starts_with("relays: no first relay") => Self::Untaken,
            ("relays", _) => Self::Relays,
            (_, why) if why.starts_with("no payment of that ID can be cancelled") => Self::Over,
            _ => Self::Other,
        }
    }
}

impl App {
    /// Goes on with cancelling a payment.
    pub fn cancel_step(&mut self, step: Step) -> Task<Message> {
        match (step, &mut self.cancel) {
            (Step::Ask(entry), none) => {
                *none = Some(Asking { entry, passphrase: Secret::default(), busy: false, refused: None });
                return iced::widget::operation::focus(FIELD);
            }
            (Step::Typed(typed), Some(asking)) if !asking.busy => asking.passphrase = typed,
            (Step::Yes(direct), Some(asking)) => {
                let Some(service) = self.service.as_ref().map(Arc::clone) else { return Task::none() };
                let Some((passphrase, id)) = asking.begun() else { return Task::none() };
                let asked = move || cancel(&service, &passphrase, &id, direct);
                return Task::perform(off(asked), |answer| Message::Cancel(Step::Answered(answer)));
            }
            (Step::Answered(answer), Some(asking)) => {
                // One that may be on its way is kept by the wallet and sent again until a block holds it or the payment.
                let refused = answer.err().filter(|refusal| refusal.code != "waits");
                asking.busy = false;
                if refused.is_none() {
                    self.cancel = None;
                } else {
                    asking.refused = refused;
                }
                return self.reads(self.screen);
            }
            (Step::Close, Some(asking)) if !asking.busy => self.cancel = None,
            _ => {}
        }
        Task::none()
    }

    /// The dialog: the payment, what cancelling it does, the passphrase, and why it was refused if it was.
    pub fn cancel_asking<'a>(&'a self, asking: &'a Asking) -> Element<'a, Message> {
        let close = Message::Cancel(Step::Close);
        let why = asking.refused.as_ref().map(Why::of);
        let title = text(word("cancel.title")).size(20).font(style::BOLD).color(style::now().head);
        let x = button(icon("x", 18.0, style::now().ink)).style(style::inside).width(40).height(40).padding(10);
        let x = (!asking.busy).then(|| x.on_press(close.clone()));
        let amount = format!("{} {}", self.amount(coins(asking.entry.amount)), word("unit.nlz"));
        let page = column![row![title.width(Length::Fill)].push(x).align_y(Alignment::Center)]
            .push(line("activity.detail", asking.entry.title()))
            .push(line("send.amount", amount))
            .spacing(20);
        let warned = |said: String| text(said).color(style::now().warn);
        if why == Some(Why::Over) {
            let done = button(text(word("site.close")).font(style::BOLD)).style(style::act).padding([14, 24]);
            let page = page
                .push(text(word("cancel.over")).color(style::now().ink))
                .push(row![space().width(Length::Fill), done.on_press(close)]);
            return container(page).style(style::dialog).padding(28).max_width(544).into();
        }
        let refused = match (why, &asking.refused) {
            (Some(Why::Passphrase), _) => Some(word("send.passphrase.wrong").to_owned()),
            (Some(Why::Relays), _) => Some(word("cancel.relays").to_owned()),
            (Some(Why::Untaken), _) => Some(word("cancel.untaken").to_owned()),
            (_, refused) => refused.as_ref().map(|refusal| refusal.message.clone()),
        };
        let typed = |typed| Message::Cancel(Step::Typed(typed));
        let yes = |direct| Message::Cancel(Step::Yes(direct));
        let field = labelled(word("send.passphrase"), &asking.passphrase, typed, yes(false), |field| {
            field.secure(true).id(FIELD)
        });
        let ready = !asking.busy && !asking.passphrase.0.is_empty();
        let go =
            button(text(word(if asking.busy { "activity.state.cancelling" } else { "cancel.yes" })).font(style::BOLD))
                .style(style::act)
                .padding([14, 24])
                .on_press_maybe(ready.then(|| yes(false)));
        let no = button(text(word("cancel.no"))).style(style::tall).padding([14, 22]);
        // Sent to the node as it is only when the person asks, as with a payment.
        let direct = (why == Some(Why::Relays)).then(|| {
            let direct = button(text(word("failed.direct"))).style(style::plain).padding([10, 16]);
            column![note(word("failed.direct.note")), direct.on_press_maybe(ready.then(|| yes(true)))].spacing(8)
        });
        let page = page
            .push(text(word("cancel.lead")).color(style::now().ink))
            .push(column![field].push(refused.map(warned)).spacing(8))
            .push(direct)
            .push(
                row![space().width(Length::Fill)].push((!asking.busy).then(|| no.on_press(close))).push(go).spacing(12),
            );
        container(page).style(style::dialog).padding(28).max_width(544).into()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::wallet::Cancel;
    use crate::{Screen, Shown};
    use iced_test::simulator;

    /// A public payment sent two blocks ago or more, no block holding it.
    fn sent(cancel: Cancel) -> Entry {
        Entry {
            id: "ab".to_owned(),
            kind: "activity.kind.sent_public",
            thing: None,
            amount: 60_000_000,
            came: false,
            block: None,
            mined: false,
            memo: String::new(),
            relays: None,
            cancel,
        }
    }

    fn refusal(code: &str, message: &str) -> Refusal {
        Refusal { code: code.to_owned(), message: message.to_owned() }
    }

    /// The pictures of this: the payment opened in Activity, as it stands, and the dialog.
    pub const SCREENS: [(Screen, &str); 8] = [
        (Screen::Activity, "activity-can-cancel"),
        (Screen::Activity, "activity-cancel-asks"),
        (Screen::Activity, "activity-cancel-busy"),
        (Screen::Activity, "activity-cancel-wrong"),
        (Screen::Activity, "activity-cancel-relays"),
        (Screen::Activity, "activity-cancel-over"),
        (Screen::Activity, "activity-cancelling"),
        (Screen::Activity, "activity-cancelled"),
    ];

    /// `app` as the picture `name` has it, if it is one of these.
    pub fn drawn(name: &str, mut app: App) -> App {
        if !SCREENS.iter().any(|(_, screen)| *screen == name) {
            return app;
        }
        let cancel = match name {
            "activity-cancelling" => Cancel::Waits,
            "activity-cancelled" => Cancel::Done,
            _ => Cancel::Can,
        };
        let at = if cancel == Cancel::Done { app.activity.0.len() - 1 } else { 0 };
        app.activity.0.insert(at, sent(cancel));
        app.activity.2 = Some(at);
        let refused = match name {
            "activity-cancel-wrong" => Some(refusal("passphrase", "")),
            "activity-cancel-relays" => Some(refusal("relays", "relays: fewer than three registered relays answered")),
            "activity-cancel-over" => {
                Some(refusal("node", "no payment of that ID can be cancelled: `sent` lists them"))
            }
            _ => None,
        };
        let passphrase = Secret("a passphrase".to_owned());
        app.cancel = (name.starts_with("activity-cancel-")).then(|| Asking {
            entry: sent(cancel),
            passphrase,
            busy: name.ends_with("busy"),
            refused,
        });
        app
    }

    fn app(cancel: Cancel) -> App {
        let mut app = App::at(std::env::temp_dir().join("null0z-no-such-folder"));
        (app.screen, app.activity) = (Screen::Activity, (vec![sent(cancel)], Shown::All, Some(0)));
        app
    }

    #[test]
    fn an_opened_payment_stays_open_as_blocks_come_in() {
        let mut app = app(Cancel::Can);
        let mined = Entry { id: "cd".to_owned(), block: Some(785), mined: true, ..sent(Cancel::No) };
        app.list(vec![mined.clone(), sent(Cancel::Waits)]);
        assert!(simulator(app.view()).find(word("activity.detail")).is_ok(), "open where it now stands");
        assert_eq!(app.activity.2.and_then(|at| app.lines().nth(at)), Some(&sent(Cancel::Waits)));
        app.list(vec![mined]);
        assert_eq!(app.activity.2, None, "closed once the wallet lists it no more");
        app.activity.2 = Some(0);
        let _ = app.go(Screen::Home);
        assert_eq!(app.activity.2, None, "closed when the person leaves the screen");
    }

    #[test]
    fn only_a_payment_the_wallet_says_can_be_cancelled_has_the_button() {
        for (cancel, state) in [
            (Cancel::No, "activity.state.waiting"),
            (Cancel::Can, "activity.state.waiting"),
            (Cancel::Waits, "activity.state.cancelling"),
            (Cancel::Done, "activity.state.cancelled"),
        ] {
            let mut app = app(cancel);
            let mut drawn = simulator(app.view());
            assert_eq!(drawn.find(word("cancel.yes")).is_ok(), cancel == Cancel::Can, "{cancel:?}");
            assert!(drawn.find(word(state)).is_ok(), "{cancel:?}");
            drop(drawn);
            // A cancelled one waits for nothing.
            app.activity = (std::mem::take(&mut app.activity.0), Shown::Waiting, None);
            assert_eq!(simulator(app.view()).find(word("activity.kind.sent_public")).is_ok(), cancel != Cancel::Done);
        }
    }

    #[test]
    fn the_dialog_says_why_and_offers_what_can_help() {
        let answered = |code: &str, message: &str| {
            let mut app = app(Cancel::Can);
            let _ = app.cancel_step(Step::Ask(sent(Cancel::Can)));
            app.cancel.as_mut().expect("open").busy = true;
            let _ = app.cancel_step(Step::Answered(Err(refusal(code, message))));
            app
        };
        // What is said, whether it can be tried again, and whether without relays.
        for (code, message, said, again, direct) in [
            ("passphrase", "not this wallet's passphrase", word("send.passphrase.wrong"), true, false),
            ("relays", "relays: fewer than three registered relays answered", word("cancel.relays"), true, true),
            ("relays", "relays: no first relay offered it took it", word("cancel.untaken"), true, false),
            ("node", "no payment of that ID can be cancelled: `sent` lists", word("cancel.over"), false, false),
            ("node", "no answer from the node", "no answer from the node", true, false),
        ] {
            let app = answered(code, message);
            let mut drawn = simulator(app.view());
            assert!(drawn.find(said).is_ok(), "{message}");
            assert_eq!(drawn.find(word("cancel.no")).is_ok(), again, "{message}");
            assert_eq!(drawn.find(word("site.close")).is_ok(), !again, "{message}");
            assert_eq!(drawn.find(word("failed.direct")).is_ok(), direct, "{message}");
        }
        // One that may be on its way is no refusal: Activity says that it waits.
        assert!(answered("waits", "the link closed").cancel.is_none());
    }

    #[test]
    fn it_goes_by_relays_unless_the_person_presses_send_it_directly() {
        // What is asked by a press of `what`, or by Enter in the field.
        let asked = |passphrase: &str, busy: bool, what: Option<&'static str>| -> Vec<bool> {
            let mut app = app(Cancel::Can);
            let (passphrase, refused) = (Secret(passphrase.to_owned()), Some(refusal("relays", "relays: fewer")));
            app.cancel = Some(Asking { entry: sent(Cancel::Can), passphrase, busy, refused });
            let mut drawn = simulator(app.cancel_asking(app.cancel.as_ref().expect("open")));
            if let Some(what) = what {
                drawn.click(word(what)).expect("drawn");
            } else {
                drawn.click(iced::widget::Id::new(FIELD)).expect("drawn");
                let _ = drawn.tap_key(iced::keyboard::key::Named::Enter);
            }
            let yes = |message| if let Message::Cancel(Step::Yes(direct)) = message { Some(direct) } else { None };
            drawn.into_messages().filter_map(yes).collect()
        };
        assert_eq!(asked("typed", false, Some("cancel.yes")), [false]);
        assert_eq!(asked("typed", false, None), [false], "Enter");
        assert_eq!(asked("typed", false, Some("failed.direct")), [true]);
        for what in ["cancel.yes", "failed.direct"] {
            assert!(asked("", false, Some(what)).is_empty(), "{what} with no passphrase");
        }
        assert!(asked("typed", true, Some("activity.state.cancelling")).is_empty(), "while the wallet works");
    }

    #[test]
    fn the_wallet_is_asked_once_and_the_dialog_keeps_no_passphrase() {
        let (entry, passphrase) = (sent(Cancel::Can), Secret("typed".to_owned()));
        let mut asking = Asking { entry, passphrase, busy: false, refused: Some(refusal("passphrase", "")) };
        assert_eq!(asking.begun(), Some((Secret("typed".to_owned()), "ab".to_owned())));
        assert!(asking.busy && asking.refused.is_none() && asking.passphrase.0.is_empty());
        asking.passphrase = Secret("typed".to_owned());
        assert_eq!(asking.begun(), None, "Enter again while it works");
        (asking.busy, asking.passphrase) = (false, Secret::default());
        assert_eq!(asking.begun(), None, "nothing typed");
    }

    #[test]
    fn a_cancelled_payment_is_not_taken_for_one_just_sent() {
        let mut app = app(Cancel::No);
        let relays = crate::wallet::Relays { signed: 3, of: 4, confirmed: true };
        (app.just, app.sent) = (Some((vec![sent(Cancel::No)], 5)), ("ab".to_owned(), Some(relays)));
        app.list(vec![sent(Cancel::Done)]);
        assert!(app.just.is_some(), "it is listed until the wallet lists it");
        assert!(app.sent.1.is_none(), "and the relays' word goes with one that was cancelled");
    }

    #[test]
    fn what_the_wallet_answers_is_no_sign_of_the_person() {
        let mut app = app(Cancel::Can);
        let before = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(60)).expect("a minute ago");
        app.touched = before;
        let _ = app.update(Message::Cancel(Step::Answered(Ok(()))));
        assert_eq!(app.touched, before);
        let _ = app.update(Message::Cancel(Step::Close));
        assert!(app.touched > before, "a press is one");
    }

    #[test]
    fn it_holds_while_the_wallet_works_and_goes_with_the_lock() {
        let mut app = app(Cancel::Can);
        let _ = app.cancel_step(Step::Ask(sent(Cancel::Can)));
        assert!(app.at_hand(), "a site's request waits its turn");
        app.cancel.as_mut().expect("open").busy = true;
        let _ = app.cancel_step(Step::Close);
        let _ = app.cancel_step(Step::Typed(Secret("typed".to_owned())));
        assert!(app.cancel.as_ref().is_some_and(|asking| asking.passphrase.0.is_empty()), "kept, and nothing typed");
        let _ = app.lock();
        assert!(app.cancel.is_none());
        let _ = app.update(Message::Cancel(Step::Ask(sent(Cancel::Can))));
        assert!(app.cancel.is_none(), "nothing opens over a locked wallet");
    }
}
