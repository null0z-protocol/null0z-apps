//! Send's list of people: those added before the one in the fields, all paid in one payment with one proof.

use crate::wallet::{self, Payee};
use crate::words::{said, word};
use crate::{App, Message, Payment, Screen, Secret, cap, line, short, style};
use iced::widget::{button, column, row, space, text};
use iced::{Alignment, Element, Length};

/// The most people one payment pays: a transaction's 16 notes less the change.
pub const MOST: usize = 15;

impl App {
    /// The person in the fields, if they name one a list may hold: a private address and an amount above nothing.
    pub fn person(&self) -> Option<Payee> {
        let to = self.fields[0].0.trim();
        let amount = wallet::units(&self.fields[1].0).filter(|amount| *amount > 0)?;
        let named = !to.is_empty() && !wallet::public(to);
        named.then(|| Payee { to: to.to_owned(), amount, memo: self.fields[2].0.clone() })
    }

    /// Puts the person in the fields on the list, leaving the fields for the next, or takes one off it; whether
    /// `message` asked for either.
    pub fn people_step(&mut self, message: &Message) -> bool {
        match *message {
            Message::PersonAdd => {
                if let Some(person) = self.person().filter(|_| self.people.len() + 1 < MOST) {
                    self.people.push(person);
                    self.fields[..3].fill(Secret::default());
                    self.all = None;
                }
            }
            Message::PersonDrop(at) => {
                if at < self.people.len() {
                    self.people.remove(at);
                    self.all = None;
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether the list alone is paid: there is one, and nothing in the fields.
    pub fn listed_alone(&self) -> bool {
        self.screen == Screen::Send && !self.people.is_empty() && self.fields[..3].iter().all(|f| f.0.trim().is_empty())
    }

    /// What those on the list are paid together, in units.
    pub fn owed(&self) -> u64 {
        if self.screen != Screen::Send {
            return 0;
        }
        self.people.iter().fold(0, |sum, person| sum.saturating_add(person.amount))
    }

    /// The payment to those on the list and to the person in the fields, if there is one there.
    pub fn listed_payment(&self) -> Option<Payment> {
        let mut others = self.people.clone();
        let last = if self.listed_alone() { others.pop() } else { self.person() }?;
        Some(Payment { to: last.to, amount: last.amount, memo: last.memo, public: false, others })
    }

    /// Those on the list, each with a button that takes them off.
    pub fn people_listed(&self) -> Option<Element<'_, Message>> {
        let listed = self.people.iter().enumerate().map(|(at, person)| {
            let amount = format!("{} {}", wallet::coins(person.amount), word("unit.nlz"));
            let drop = button(text(word("send.people.drop")).size(13)).style(style::plain).padding([6, 12]);
            let who = column![text(format!("{}. {}", at + 1, short(&person.to))).font(style::MONO).size(13)]
                .push((!person.memo.is_empty()).then(|| text(&person.memo).size(13).color(style::now().muted)))
                .spacing(4)
                .width(Length::Fill);
            row![who, text(amount), drop.on_press(Message::PersonDrop(at))]
                .spacing(16)
                .align_y(Alignment::Center)
                .into()
        });
        (!self.people.is_empty()).then(|| {
            column![cap("send.people"), iced::widget::Column::with_children(listed).spacing(12)].spacing(12).into()
        })
    }

    /// The review's line To: who is paid, `to` the address in the fields.
    pub fn paid_to<'a>(&self, to: &str) -> Element<'a, Message> {
        let alone = self.listed_alone();
        let to = self.people.last().filter(|_| alone).map_or(to, |last| &last.to);
        to_line(to, self.people.len() + usize::from(!alone))
    }

    /// The button that puts the person in the fields on the list; it waits until they name one.
    pub fn person_button(&self) -> Element<'_, Message> {
        let ready = self.person().is_some() && self.people.len() + 1 < MOST;
        let add = button(text(word("send.people.add")).size(13)).style(style::plain).padding([8, 14]);
        row![add.on_press_maybe(ready.then_some(Message::PersonAdd)), space().width(Length::Fill)].into()
    }
}

/// What a payment to `people` that stopped part way says: the units `left` unpaid, to whom if there is a list, and
/// those that may be on their way. They are paid in their order, so the unpaid are the last ones, the first of these
/// perhaps in part.
pub fn stopped(people: &[Payee], left: u64, waits: u64, why: &str) -> String {
    let (mut rest, mut lines) = (left, Vec::new());
    for person in people.iter().rev().filter(|_| people.len() > 1) {
        let unpaid = person.amount.min(rest);
        rest -= unpaid;
        if unpaid > 0 {
            lines.push(format!("{}  {} {}", short(&person.to), wallet::coins(unpaid), word("unit.nlz")));
        }
    }
    let mut said = vec![crate::words::said("sent.some.left", &[("left", &wallet::coins(left)), ("why", why)])];
    said.extend(lines.into_iter().rev());
    if waits > 0 {
        said.push(crate::words::said("sent.some.waits", &[("waits", &wallet::coins(waits))]));
    }
    said.join("\n")
}

/// The line To of a payment to `people` in all, whose only or last address is `to`.
pub fn to_line<'a>(to: &str, people: usize) -> Element<'a, Message> {
    line("send.to", if people > 1 { said("send.people.count", &[("n", &people.to_string())]) } else { short(to) })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::tests::on;
    use crate::wallet::Refusal;

    /// The pictures of this: a list being written, one that is paid, and one stopped part way.
    pub const SCREENS: [(Screen, &str); 3] =
        [(Screen::Send, "send-people"), (Screen::Sent, "sent-people"), (Screen::Failed, "failed-some")];

    /// `app` as the picture `name` has it, if it is one of these.
    pub fn drawn(name: &str, mut app: App) -> App {
        let person = |to: &str, amount, memo: &str| Payee { to: to.to_owned(), amount, memo: memo.to_owned() };
        if name == "send-people" || name == "sent-people" {
            let people = vec![
                person("nlzt0s1c44ab2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8", 4_000_000_000, "Rent, January"),
                person("nlzt0s77e0ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e8a01", 250_000_000, ""),
            ];
            (app.payment.0.others, app.people) = (people.clone(), people);
            app.fields[0] = Secret(app.payment.0.to.clone());
        }
        if name == "failed-some" {
            let to = &app.payment.0.to;
            let people = [person(to, 100_000_000, ""), person(to, 250_000_000, "")];
            let message = stopped(&people, 250_000_000, 100_000_000, "the link to the node ended");
            app.failure = Some(Refusal { code: "some".to_owned(), message });
        }
        app
    }

    /// Send with nothing in its fields and enough in the private balance.
    fn send() -> App {
        let mut app = on(Screen::Send);
        app.fields.fill(Secret::default());
        (app.public_pay.0, app.moves, app.priced) = (false, (0, false), None);
        app
    }

    /// Types one person into the fields.
    fn typed(app: &mut App, to: &str, amount: &str, memo: &str) {
        for (at, text) in [to, amount, memo].into_iter().enumerate() {
            let _ = app.step(Message::Typed(at, Secret(text.to_owned())));
        }
    }

    #[test]
    fn several_people_are_one_payment() {
        let mut app = send();
        typed(&mut app, "nlzt0aa", "1.5", "rent");
        let _ = app.step(Message::PersonAdd);
        assert!(app.people.len() == 1 && app.fields[..3].iter().all(|field| field.0.is_empty()));
        // The list alone, of one: an ordinary payment.
        let one = app.payment().expect("one person");
        assert!(
            one.others.is_empty()
                && (one.to.as_str(), one.amount, one.memo.as_str()) == ("nlzt0aa", 150_000_000, "rent")
        );
        typed(&mut app, "nlzt0bb", "2", "");
        let both = app.payment().expect("two people");
        let people = both.people();
        assert_eq!(people.iter().map(|person| person.to.as_str()).collect::<Vec<_>>(), ["nlzt0aa", "nlzt0bb"]);
        assert_eq!((both.total(), both.entries(false).len()), (350_000_000, 2));
        // Half a person in the fields is nobody's payment, and no payment leaves them out in silence.
        typed(&mut app, "nlzt0bb", "", "");
        assert!(app.payment().is_none());
        typed(&mut app, "", "", "");
        let _ = app.step(Message::PersonDrop(0));
        assert!(app.people.is_empty() && app.payment().is_none());
        let _ = app.step(Message::PersonDrop(0));
    }

    #[test]
    fn a_public_address_goes_on_no_list() {
        let mut app = send();
        typed(&mut app, "rnlz1shop", "1", "");
        let _ = app.step(Message::PersonAdd);
        assert!(app.people.is_empty() && app.payment().is_some(), "alone it is paid in the open");
        typed(&mut app, "nlzt0aa", "1", "");
        let _ = app.step(Message::PersonAdd);
        typed(&mut app, "rnlz1shop", "1", "");
        app.public_pay.0 = true;
        assert!(app.payment().is_none() && app.missing() == Some("send.people.private"));
        assert!(!app.pays_publicly("rnlz1shop"), "the list is paid from the private balance");
    }

    #[test]
    fn the_list_counts_against_the_balance_and_has_an_end() {
        let mut app = send();
        app.later = None;
        app.balances = Some(("10".to_owned(), "0".to_owned()));
        typed(&mut app, "nlzt0aa", "6", "");
        let _ = app.step(Message::PersonAdd);
        assert!(app.short().is_none() && app.payment().is_some());
        typed(&mut app, "nlzt0bb", "4", "");
        assert!(app.short().is_some() && app.payment().is_none(), "ten in all leaves no fee");
        app.all(wallet::FEE, false);
        assert_eq!(app.fields[1].0, "3.99999");
        assert!(app.payment().is_some_and(|payment| payment.total() + wallet::FEE == 1_000_000_000));
        // One is left for the fields, so that the list and they are never more than a payment pays.
        app.people = vec![Payee { to: "nlzt0aa".to_owned(), amount: 1, memo: String::new() }; MOST - 1];
        typed(&mut app, "nlzt0bb", "1", "");
        let _ = app.step(Message::PersonAdd);
        assert_eq!((app.people.len(), app.payment().map(|payment| payment.people().len())), (MOST - 1, Some(MOST)));
    }

    #[test]
    fn a_payment_stopped_part_way_names_who_is_unpaid() {
        let person = |to: &str, amount| Payee { to: to.to_owned(), amount, memo: String::new() };
        let people = [person("nlzt0aa", 500_000_000), person("nlzt0bb", 700_000_000), person("nlzt0cc", 200_000_000)];
        let lines = |left, waits| stopped(&people, left, waits, "why").lines().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(lines(900_000_000, 0)[1..], ["nlzt0bb  7 NLZ", "nlzt0cc  2 NLZ"]);
        // The second in part, the rest of it perhaps on its way.
        let part = lines(400_000_000, 100_000_000);
        assert_eq!(part[1..3], ["nlzt0bb  2 NLZ", "nlzt0cc  2 NLZ"]);
        assert!(part.len() == 4 && part[0].contains("4 NLZ") && part[3].contains("1 NLZ"));
        assert_eq!(stopped(&people[..1], 5, 0, "why").lines().count(), 1, "one person needs no list");
        // And the screen shows it, with no button that sends the whole again.
        for (code, title) in [("some", "sent.some.title"), ("none", "waits.title")] {
            let mut app = on(Screen::Sending);
            app.paid(Err(Refusal { code: code.to_owned(), message: stopped(&people, 200_000_000, 0, "why") }));
            let mut drawn = iced_test::simulator(app.view());
            assert!(drawn.find(word(title)).is_ok(), "{code}");
            assert!(drawn.find(stopped(&people, 200_000_000, 0, "why").as_str()).is_ok());
            assert!(drawn.find(word("failed.again")).is_err());
        }
    }

    #[test]
    fn a_refused_list_comes_back_whole_and_a_locked_one_is_wiped() {
        let mut app = send();
        typed(&mut app, "nlzt0aa", "1", "a");
        let _ = app.step(Message::PersonAdd);
        typed(&mut app, "nlzt0bb", "2", "b");
        app.payment.0 = app.payment().expect("two people");
        let sent = app.payment.0.clone();
        (app.screen, app.from) = (Screen::Sending, Screen::Send);
        app.paid(Err(Refusal { code: "passphrase".to_owned(), message: String::new() }));
        assert!(app.screen == Screen::Send && app.payment() == Some(sent.clone()), "as it was");
        app.screen = Screen::Sending;
        app.paid(Ok("ab".to_owned()));
        let listed = app.just.as_ref().map(|(just, _)| just.iter().map(|entry| entry.amount).collect::<Vec<_>>());
        assert_eq!(listed, Some(vec![100_000_000, 200_000_000]), "a line for each, as the wallet lists them");
        let _ = app.step(Message::Lock);
        assert!(app.people.is_empty() && app.payment.0 == Payment::default() && app.just.is_none());
    }
}
