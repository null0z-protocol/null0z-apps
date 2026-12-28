//! The private contracts the wallet follows: what each holds and its rule, shown whole before anything is paid into it;
//! a payment in, a call, and what comes back. A rule's words are its maker's, so they show as the rule's and nowhere
//! else: the app names a contract by its number.

use crate::cancel::Why;
use crate::items::{Given, Order, why};
use crate::wallet::{self, Refusal, Secret, Service, Thing, Value};
use crate::words::said;
use crate::{App, Chain, Message, beneath, cap, grouped, icon, labelled, line, note, off, short, style, word};
use iced::widget::{Column, button, column, container, row, space, text};
use iced::{Alignment, Element, Length, Task};
use rpc::Json;
use std::time::Duration;

/// The passphrase field's name, by which typing is sent to it.
const FIELD: &str = "rules";

/// What lies in a contract, or was paid into one: coins, and what is beside them.
#[derive(Clone, Debug, PartialEq)]
pub struct Sum {
    coins: u64,
    /// With no issuer while the wallet does not know what it is.
    thing: Option<Thing>,
    /// The words of its state: each its name, its value, and whether that is this wallet's name.
    state: Vec<(String, String, bool)>,
    /// From which block who paid it in can take it back, whatever the rule says, and whether that is this wallet.
    back: Option<(u64, bool)>,
    /// Whether someone paid it in, and no call left it so. Where not, nothing is known of that, and nothing is said.
    paid_in: bool,
    /// Whether a payment on its way takes it.
    waits: bool,
}

impl Sum {
    fn read(json: &Json) -> Self {
        let text = |json: &Json, key| json.get(key).text().unwrap_or_default().to_owned();
        let yes = |json: &Json, key| matches!(json.get(key), Json::Bool(true));
        let words = each(json, "state").iter().map(|of| (text(of, "name"), text(of, "value"), yes(of, "own")));
        let back = json.get("back");
        Self {
            coins: json.get("coins").number().unwrap_or(0),
            thing: matches!(json.get("thing"), Json::Object(_)).then(|| wallet::thing(json.get("thing"))),
            state: words.collect(),
            back: back.get("height").number().map(|height| (height, yes(back, "own"))),
            paid_in: yes(json, "paid_in"),
            waits: yes(json, "waits"),
        }
    }
}

/// A contract the wallet follows.
#[derive(Clone, Debug, PartialEq)]
pub struct Contract {
    number: u64,
    rule: String,
    /// This wallet's name in it, for whoever pays in.
    own: String,
    /// What it holds. A call takes the first.
    holds: Vec<Sum>,
}

/// What this wallet paid into a contract and nobody has taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Back {
    place: u64,
    height: u64,
    sum: Sum,
}

/// The wallet's `rule-list`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    contracts: Vec<Contract>,
    backs: Vec<Back>,
}

impl Lists {
    fn read(ok: &Json) -> Self {
        let number = |json: &Json, key| json.get(key).number().unwrap_or(0);
        let text = |json: &Json, key| json.get(key).text().unwrap_or_default().to_owned();
        let contract = |json: &Json| Contract {
            number: number(json, "number"),
            rule: text(json, "rule"),
            own: text(json, "own"),
            holds: each(json, "holds").iter().map(Sum::read).collect(),
        };
        let back =
            |json: &Json| Back { place: number(json, "place"), height: number(json, "height"), sum: Sum::read(json) };
        Self {
            contracts: each(ok, "contracts").iter().map(contract).collect(),
            backs: each(ok, "backs").iter().map(back).collect(),
        }
    }
}

/// The list `name` of `json`, empty if it has none.
fn each<'a>(json: &'a Json, name: &str) -> &'a [Json] {
    if let Json::List(each) = json.get(name) { each } else { &[] }
}

/// A rule or a contract read back by the wallet.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    /// The text the person brought.
    text: String,
    rule: String,
    /// The names of the words it keeps, and of those it is told.
    state: Vec<String>,
    told: Vec<String>,
    contract: bool,
}

impl Read {
    fn ask(service: &Service, text: String) -> Result<Self, Refusal> {
        let ok = service.ask("rule-read", &[("text", Value::Text(&text))])?;
        let names = |of| each(&ok, of).iter().filter_map(|name| name.text().map(str::to_owned)).collect();
        Ok(Self {
            rule: ok.get("rule").text().unwrap_or_default().to_owned(),
            state: names("state"),
            told: names("told"),
            contract: matches!(ok.get("contract"), Json::Bool(true)),
            text,
        })
    }
}

/// What the wallet says an order would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    fee: u64,
    /// Each condition of the rule, and whether it is met: all must be.
    needs: Vec<(String, bool)>,
    /// What the contract holds then; none if it ends.
    then: Option<Sum>,
}

impl Told {
    fn ask(service: &Service, order: &Order) -> Result<Self, Refusal> {
        if order.call == "rule-back" {
            return Ok(Self { fee: order.fee(service)?, needs: Vec::new(), then: None });
        }
        let ok = order.ask(service, "rule-ask", vec![("for", Value::Text(order.call))])?;
        let need = |need: &Json| {
            (need.get("says").text().unwrap_or_default().to_owned(), matches!(need.get("holds"), Json::Bool(true)))
        };
        let fee = ok.get("fee").number();
        let fee = fee.ok_or_else(|| Refusal { code: String::new(), message: word("error.ended").to_owned() })?;
        let then = matches!(ok.get("then"), Json::Object(_)).then(|| Sum::read(ok.get("then")));
        Ok(Self { fee, needs: each(&ok, "needs").iter().map(need).collect(), then })
    }

    fn allowed(&self) -> bool {
        self.needs.iter().all(|(_, met)| *met)
    }
}

/// What a form is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Following a contract, or making one of a rule: what was pasted, once read.
    Add(Option<Read>),
    /// Paying into the contract with this number.
    Pay(u64),
    /// Calling it, and what it holds now.
    Call(u64, Sum),
    /// Taking back what was paid in.
    Take(Back),
}

impl Act {
    fn word(&self) -> &'static str {
        match self {
            Self::Add(None) => "rules.add",
            Self::Add(Some(read)) if read.contract => "rules.join",
            Self::Add(Some(_)) => "rules.new",
            Self::Pay(_) => "rules.pay",
            Self::Call(..) => "rules.call",
            Self::Take(_) => "rules.take",
        }
    }
}

/// What a field of a form says.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    /// The coins paid in, and the block they come back from.
    Coins,
    Until,
    /// The coins and the amount a contract holds after a call.
    Stays,
    Holds,
    /// Whom a call pays, the coins and the amount.
    To,
    Paid,
    Gives,
    /// How much of the token brought.
    Much,
    /// A word of the state, and one the rule is told, by its name.
    Set(String),
    Tell(String),
}

impl Slot {
    fn label(&self) -> &str {
        match self {
            Self::Coins => word("send.amount"),
            Self::Until => word("rules.until"),
            Self::Stays => word("rules.stays"),
            Self::Holds => word("rules.much"),
            Self::To => word("rules.to"),
            Self::Paid => word("rules.coins"),
            Self::Gives => word("rules.gives"),
            Self::Much => word("rules.brought"),
            Self::Set(name) | Self::Tell(name) => name,
        }
    }
}

/// A form being filled, and beside it what it would do.
#[derive(Debug)]
pub struct Asking {
    act: Act,
    fields: Vec<(Slot, Secret)>,
    /// The token or NFT that goes with it.
    with: Option<(u64, Thing)>,
    /// Whether the contract ends with the call.
    ends: bool,
    passphrase: Secret,
    /// The order last asked about, and what the wallet said of it once it has.
    priced: Option<(Order, Option<Result<Told, Refusal>>)>,
    /// Whether the wallet is at work on it: until it answers the form stays.
    busy: bool,
    /// Why the wallet did not do it when last asked, or could not read what was pasted.
    refused: Option<Refusal>,
}

impl Asking {
    fn new(act: Act, names: Option<&Read>) -> Self {
        let mut slots = match &act {
            Act::Pay(_) => vec![Slot::Coins, Slot::Until],
            Act::Call(_, sum) if sum.thing.is_some() => {
                vec![Slot::Stays, Slot::Holds, Slot::To, Slot::Paid, Slot::Gives]
            }
            Act::Call(..) => vec![Slot::Stays, Slot::To, Slot::Paid],
            Act::Add(_) | Act::Take(_) => Vec::new(),
        };
        if let Some(names) = names {
            slots.extend(names.state.iter().cloned().map(Slot::Set));
            let told = names.told.iter().filter(|_| matches!(act, Act::Call(..)));
            slots.extend(told.cloned().map(Slot::Tell));
        }
        Self {
            act,
            fields: slots.into_iter().map(|slot| (slot, Secret::default())).collect(),
            with: None,
            ends: false,
            passphrase: Secret::default(),
            priced: None,
            busy: false,
            refused: None,
        }
    }

    /// What is typed in `slot`, if anything.
    fn typed(&self, slot: &Slot) -> Option<&str> {
        let (_, typed) = self.fields.iter().find(|(own, _)| own == slot)?;
        Some(typed.0.trim()).filter(|typed| !typed.is_empty())
    }

    /// The words typed of the state or of those told, as the field `call` takes, if any is; `None` if one has to be
    /// said and is not.
    fn words(&self, call: &'static str, all: bool) -> Option<Vec<(&'static str, Given)>> {
        let told = call == "tell";
        let own = self.fields.iter().filter_map(|(slot, typed)| match slot {
            Slot::Set(name) if !told => Some((name.as_str(), typed.0.trim())),
            Slot::Tell(name) if told => Some((name.as_str(), typed.0.trim())),
            _ => None,
        });
        let own: Vec<_> = own.collect();
        let said: Vec<_> = own.iter().filter(|(_, typed)| !typed.is_empty()).collect();
        if all && said.len() < own.len() {
            return None;
        }
        let said: Vec<_> = said.into_iter().map(|(name, typed)| (*name, Value::Text(typed))).collect();
        Some((!said.is_empty()).then(|| (call, Given::Json(wallet::object(&said)))).into_iter().collect())
    }

    /// Whether the address typed is a public one: a contract pays private ones.
    fn wrong(&self) -> bool {
        self.typed(&Slot::To).is_some_and(wallet::public)
    }

    /// Whom a call pays, as the field it takes, if anyone; `None` if the address is there without a sum, or a sum without it.
    fn paid(&self) -> Option<Vec<(&'static str, Given)>> {
        let (to, much) = (self.typed(&Slot::To), self.typed(&Slot::Gives));
        let coins = self.typed(&Slot::Paid).map(wallet::units);
        let (Some(to), false) = (to, coins.is_none() && much.is_none()) else {
            return (to.is_none() && coins.is_none() && much.is_none()).then(Vec::new);
        };
        let mut fields = vec![("address", Value::Text(to)), ("coins", Value::Number(coins.unwrap_or(Some(0))?))];
        fields.extend(much.map(|much| ("much", Value::Text(much))));
        Some(vec![("to", Given::Json(wallet::object(&fields)))])
    }

    /// The call the form makes as it stands; none while something is missing or wrong.
    fn order(&self) -> Option<Order> {
        let mut fields = Vec::new();
        let call = match &self.act {
            Act::Add(read) => {
                let read = read.as_ref()?;
                let (call, name) = if read.contract { ("rule-join", "text") } else { ("rule-new", "rule") };
                return Some(Order { call, fields: vec![(name, Given::Text(read.text.clone()))] });
            }
            Act::Take(back) => {
                return Some(Order { call: "rule-back", fields: vec![("place", Given::Number(back.place))] });
            }
            Act::Pay(number) => {
                fields.push(("number", Given::Number(*number)));
                fields.push(("coins", Given::Number(wallet::units(self.typed(&Slot::Coins)?)?)));
                fields.push(("height", Given::Number(self.typed(&Slot::Until)?.parse().ok()?)));
                "rule-pay"
            }
            Act::Call(number, _) => {
                fields.push(("number", Given::Number(*number)));
                if let Some(stays) = self.typed(&Slot::Stays) {
                    fields.push(("stays", Given::Number(wallet::units(stays)?)));
                }
                fields.extend(self.typed(&Slot::Holds).map(|holds| ("holds", Given::Text(holds.to_owned()))));
                fields.extend(self.ends.then_some(("ends", Given::Yes)));
                fields.extend(self.paid()?);
                "rule-call"
            }
        };
        if self.wrong() {
            return None;
        }
        if let Some((place, thing)) = &self.with {
            fields.push(("item", Given::Number(*place)));
            let much = self.typed(&Slot::Much).filter(|_| thing.token.is_some());
            fields.extend(much.map(|much| ("much", Given::Text(much.to_owned()))));
        }
        fields.extend(self.words("set", call == "rule-pay")?);
        fields.extend(self.words("tell", true)?);
        Some(Order { call, fields })
    }

    /// What the wallet said of the form as it stands.
    fn told(&self) -> Option<&Result<Told, Refusal>> {
        let (priced, said) = self.priced.as_ref()?;
        said.as_ref().filter(|_| self.order().as_ref() == Some(priced))
    }

    /// Whether the wallet can be asked: it has said what this does, the rule allows it, and the passphrase is typed.
    fn ready(&self) -> bool {
        let said = match self.act {
            Act::Add(_) => self.order().is_some(),
            _ => matches!(self.told(), Some(Ok(told)) if told.allowed()),
        };
        said && !self.busy && !self.passphrase.0.is_empty()
    }

    /// What the wallet is asked with: once, until it answers.
    fn begun(&mut self) -> Option<(Secret, Order)> {
        let order = self.order().filter(|_| self.ready())?;
        (self.busy, self.refused) = (true, None);
        Some((std::mem::take(&mut self.passphrase), order))
    }

    /// The next of `own` to go with it, and after the last none.
    fn turn(&mut self, own: &[(u64, Thing)]) {
        let at = self.with.as_ref().map(|(place, _)| own.iter().position(|(at, _)| at == place));
        self.with = own.get(at.map_or(0, |at| at.map_or(own.len(), |at| at + 1))).cloned();
        self.fields.retain(|(slot, _)| *slot != Slot::Much);
        if let Some((amount, _)) = self.with.as_ref().and_then(|(_, thing)| thing.token.as_ref()) {
            self.fields.push((Slot::Much, Secret(amount.clone())));
        }
    }
}

/// What the page of private contracts keeps while the wallet is open.
#[derive(Debug, Default)]
pub struct Rules {
    lists: Option<Lists>,
    /// The number of the contract opened.
    picked: Option<u64>,
    asking: Option<Asking>,
    /// What came of the last thing done.
    said: Option<String>,
}

impl Rules {
    /// Whether the wallet is at work on a form of this page.
    pub fn busy(&self) -> bool {
        self.asking.as_ref().is_some_and(|asking| asking.busy)
    }

    /// The person went to another screen, or came back: a form is not kept, but for one the wallet works on.
    pub fn left(&mut self) {
        if !self.busy() {
            (self.asking, self.said) = (None, None);
        }
    }
}

/// What the person did on the page, or what the wallet answered.
#[derive(Clone, Debug)]
pub enum Step {
    /// The contracts as the wallet has them.
    Listed(Lists),
    /// One opened, by its number.
    Pick(u64),
    /// A name of this wallet's, for the clipboard.
    Copy(String),
    /// The text of the contract with this number, for the clipboard.
    File(u64),
    Copied(Result<String, Refusal>),
    /// A form opened.
    Ask(Act),
    /// The words the rule of the form's contract has.
    Named(Act, Result<Read, Refusal>),
    /// The clipboard's text, for a contract to add.
    Paste,
    Pasted(Option<String>),
    /// What was pasted, read.
    Brought(Result<Read, Refusal>),
    /// A field's text.
    Typed(usize, Secret),
    /// The next of the wallet's own to go with it.
    With,
    /// The contract ends with the call, or goes on.
    Ends,
    /// The passphrase as typed.
    Passphrase(Secret),
    /// The form has made this order for half a second.
    Rested(Order),
    /// What it would do.
    Priced(Order, Result<Told, Refusal>),
    /// Yes; with `true`, sent to the node as it is and not by relays.
    Yes(bool),
    /// The wallet's answer.
    Answered(Result<(), Refusal>),
    /// No.
    Close,
}

impl Step {
    /// Whether it is an answer of the wallet's, and no sign of the person.
    pub fn answers(&self) -> bool {
        matches!(
            self,
            Self::Listed(_)
                | Self::Copied(_)
                | Self::Named(..)
                | Self::Brought(_)
                | Self::Rested(_)
                | Self::Priced(..)
                | Self::Answered(_)
        )
    }
}

/// A sum or a rule, as it is, in the font whose letters are all as wide.
fn mono<'a>(shown: &str) -> Element<'a, Message> {
    text(shown.to_owned()).font(style::MONO).size(13).wrapping(text::Wrapping::WordOrGlyph).into()
}

/// A wide button of the page.
fn wide<'a>(name: &'static str, pressed: Step) -> Element<'a, Message> {
    button(text(word(name)).width(Length::Fill).align_x(Alignment::Center))
        .style(style::plain)
        .padding([10, 16])
        .width(Length::Fill)
        .on_press(Message::Rules(pressed))
        .into()
}

fn named(number: u64) -> String {
    said("rules.one", &[("n", &number.to_string())])
}

impl App {
    /// Reads the contracts, and what can go with a payment into one.
    pub fn rules_read(&self) -> Task<Message> {
        let Some(service) = self.service.clone().filter(|_| self.can("rule-list")) else { return Task::none() };
        let read = Task::perform(off(move || service.ask("rule-list", &[])), |read| match read {
            Ok(ok) => Message::Rules(Step::Listed(Lists::read(&ok))),
            Err(refusal) => Message::Refused(refusal),
        });
        Task::batch([read, self.items_read()])
    }

    /// The last block the wallet has read.
    const fn block(&self) -> Option<u64> {
        match self.chain {
            Chain::Read(height) | Chain::Reading(Some(height), _) => Some(height),
            _ => None,
        }
    }

    /// Goes on with the page of private contracts.
    pub fn rules_step(&mut self, step: Step) -> Task<Message> {
        match (step, &mut self.rules.asking) {
            (Step::Listed(lists), asking) => {
                self.rules.lists = Some(lists);
                // What the wallet refused before this block it may allow now.
                if let Some(asking) = asking.as_mut().filter(|asking| !asking.busy) {
                    asking.priced = None;
                    return self.rules_rest();
                }
            }
            (Step::Pick(number), None) => (self.rules.picked, self.rules.said) = (Some(number), None),
            (Step::Copy(name), None) => {
                self.rules.said = Some(word("rules.mine.copied").to_owned());
                return iced::clipboard::write(name);
            }
            (Step::File(number), None) => {
                return self.rules_ask(move |service| {
                    let ok = service.ask("rule-file", &[("number", Value::Number(number))]);
                    Step::Copied(ok.map(|ok| ok.get("text").text().unwrap_or_default().to_owned()))
                });
            }
            (Step::Copied(Ok(text)), None) => {
                self.rules.said = Some(word("rules.copied").to_owned());
                return iced::clipboard::write(text);
            }
            (Step::Copied(Err(refusal)) | Step::Named(_, Err(refusal)), None) => self.rules.said = Some(why(&refusal)),
            (Step::Ask(act), None) => return self.rules_open(act),
            (Step::Named(act, Ok(read)), none @ None) => {
                *none = Some(Asking::new(act, Some(&read)));
                self.rules.said = None;
            }
            (step, Some(_)) => return self.rules_asked(step),
            _ => {}
        }
        Task::none()
    }

    /// Goes on with the form that is open.
    fn rules_asked(&mut self, step: Step) -> Task<Message> {
        let own = self.items_own();
        let Some(asking) = &mut self.rules.asking else { return Task::none() };
        match step {
            Step::Answered(answer) => return self.rules_answered(answer),
            _ if asking.busy => return Task::none(),
            Step::Paste => return iced::clipboard::read().map(|read| Message::Rules(Step::Pasted(read))),
            Step::Pasted(Some(text)) => return self.rules_ask(|service| Step::Brought(Read::ask(service, text))),
            Step::Brought(read) if matches!(asking.act, Act::Add(_)) => {
                asking.refused = read.as_ref().err().cloned();
                asking.act = Act::Add(read.ok());
            }
            Step::Typed(at, typed) if at < asking.fields.len() => {
                asking.fields[at].1 = typed;
                return self.rules_rest();
            }
            Step::With => {
                asking.turn(&own);
                return self.rules_rest();
            }
            Step::Ends => {
                asking.ends = !asking.ends;
                return self.rules_rest();
            }
            Step::Passphrase(typed) => asking.passphrase = typed,
            Step::Rested(order) if asking.order().as_ref() == Some(&order) => {
                if asking.priced.as_ref().is_some_and(|(priced, _)| *priced == order) {
                    return Task::none();
                }
                asking.priced = Some((order.clone(), None));
                return self.rules_ask(move |service| {
                    let told = Told::ask(service, &order);
                    Step::Priced(order, told)
                });
            }
            Step::Priced(order, told) => {
                if let Some((_, said)) = asking.priced.as_mut().filter(|(priced, _)| *priced == order) {
                    *said = Some(told);
                }
            }
            Step::Yes(direct) => {
                let Some((passphrase, order)) = asking.begun() else { return Task::none() };
                return self.rules_ask(move |service| Step::Answered(order.send(service, &passphrase, direct)));
            }
            Step::Close => self.rules.asking = None,
            _ => {}
        }
        Task::none()
    }

    fn rules_answered(&mut self, answer: Result<(), Refusal>) -> Task<Message> {
        let Some(asking) = &mut self.rules.asking else { return Task::none() };
        asking.busy = false;
        // One that may have left is not offered again: Activity shows what becomes of it.
        let told = match answer.as_ref().map_err(|refusal| refusal.code.as_str()) {
            Ok(()) if matches!(asking.act, Act::Add(_)) => "rules.added",
            Ok(()) => "sent.lead",
            Err("waits") => "waits.lead",
            Err("node" | "ended") => "failed.node.lead",
            Err(_) => {
                asking.refused = answer.err();
                return Task::none();
            }
        };
        (self.rules.asking, self.rules.said) = (None, Some(word(told).to_owned()));
        self.reads(self.screen)
    }

    /// Opens the form of `act`; one that pays or calls first asks for the words of its rule.
    fn rules_open(&mut self, act: Act) -> Task<Message> {
        let (Act::Pay(number) | Act::Call(number, _)) = act else {
            (self.rules.asking, self.rules.said) = (Some(Asking::new(act, None)), None);
            return self.rules_rest();
        };
        let lists = self.rules.lists.iter().flat_map(|lists| &lists.contracts);
        let Some(rule) = lists.into_iter().find(|of| of.number == number).map(|of| of.rule.clone()) else {
            return Task::none();
        };
        self.rules_ask(|service| Step::Named(act, Read::ask(service, rule)))
    }

    /// Asks the wallet, on a thread of its own, and goes on with its answer.
    fn rules_ask(&self, ask: impl FnOnce(&Service) -> Step + Send + 'static) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        Task::perform(off(move || ask(&service)), Message::Rules)
    }

    /// Half a second on, asks what the form would do if it still says the same: typing does not run the wallet at each
    /// key.
    fn rules_rest(&self) -> Task<Message> {
        let asking = self.rules.asking.as_ref().filter(|asking| !matches!(asking.act, Act::Add(_)));
        let Some(order) = asking.and_then(Asking::order) else { return Task::none() };
        Task::perform(off(|| std::thread::sleep(Duration::from_millis(500))), move |()| {
            Message::Rules(Step::Rested(order.clone()))
        })
    }

    /// The coins of `sum` and what lies beside them.
    fn rules_sum(&self, sum: &Sum) -> String {
        let beside = sum.thing.as_ref().map(|thing| format!(" + {}", self.thing_name(thing)));
        self.nlz(sum.coins) + &beside.unwrap_or_default()
    }

    /// A block a sum can be taken back from, or that it can be now.
    fn rules_from(&self, height: u64) -> String {
        if self.block() >= Some(height) { word("rules.now").to_owned() } else { grouped(height) }
    }

    /// A sum a contract holds: its coins, the words of its state, and who can take it back and from when. That stands on
    /// every sum: one whose payer can take it back at once is what a buyer has to see.
    fn rules_held<'a>(&self, sum: &Sum) -> Column<'a, Message> {
        let maker = sum.thing.as_ref().filter(|thing| !thing.issuer.is_empty());
        let maker = maker.map(|thing| column![cap("activity.issuer"), beneath(thing.issuer.clone())].spacing(6));
        let words = sum.state.iter().map(|(name, value, own)| {
            let value = text(if *own { word("rules.you").to_owned() } else { short(value) });
            row![mono(name), value.width(Length::Fill).align_x(Alignment::End)].spacing(24).into()
        });
        let back = sum.back.map(|(height, own)| {
            let who = word(if own { "rules.you" } else { "rules.payer" });
            column![line("rules.back", who.to_owned()), line("rules.from", self.rules_from(height))].spacing(14)
        });
        column![line("rules.holds", self.rules_sum(sum))]
            .push(maker)
            .push((!sum.state.is_empty()).then(|| Column::with_children(words).spacing(8)))
            .push(back)
            .push(sum.paid_in.then(|| note(word("rules.paid"))))
            .push(sum.waits.then(|| note(word("activity.state.waiting"))))
            .spacing(14)
    }

    /// The page: the contracts on the left and the one opened on the right, or a form and what it would do.
    pub fn rules_page(&self) -> Element<'_, Message> {
        if let Some(asking) = &self.rules.asking {
            return self.rules_form(asking);
        }
        let told = self.rules.said.as_ref().map(|told| text(told.clone()).color(style::now().ink));
        let add = button(text(word("rules.add"))).style(style::plain).padding([10, 16]);
        let add = add.on_press(Message::Rules(Step::Ask(Act::Add(None))));
        let top = row![container(column![].push(told)).width(Length::Fill), add].spacing(24);
        let Some(lists) = &self.rules.lists else {
            return column![top, note(word("activity.reading"))].spacing(16).into();
        };
        let contracts = lists.contracts.iter().map(|of| {
            let ring = container(icon("key", 18.0, style::now().dim)).style(style::ring).center_x(40).center_y(40);
            let held: Vec<_> = of.holds.iter().map(|sum| self.rules_sum(sum)).collect();
            let held = if held.is_empty() { word("rules.empty").to_owned() } else { held.join(" \u{b7} ") };
            button(row![ring, column![text(named(of.number)), beneath(held)]].spacing(12).align_y(Alignment::Center))
                .style(style::nav(self.rules.picked == Some(of.number)))
                .padding([10, 12])
                .width(Length::Fill)
                .on_press(Message::Rules(Step::Pick(of.number)))
                .into()
        });
        let backs = lists.backs.iter().map(|back| {
            let take = button(text(word("rules.take")).size(13)).style(style::plain).padding([6, 12]);
            let take = take.on_press(Message::Rules(Step::Ask(Act::Take(back.clone()))));
            let can = !back.sum.waits && self.block() >= Some(back.height);
            let from = format!("{} {}", word("rules.from"), grouped(back.height));
            let stands = if back.sum.waits { word("activity.state.waiting").to_owned() } else { from };
            let named = column![text(self.rules_sum(&back.sum)), beneath(stands)].width(Length::Fill);
            container(row![named].push(can.then_some(take)).align_y(Alignment::Center)).padding([10, 12]).into()
        });
        let backs = (!lists.backs.is_empty())
            .then(|| column![container(cap("rules.backs")).padding([0, 12]), Column::with_children(backs)].spacing(8));
        let none = lists.contracts.is_empty() && lists.backs.is_empty();
        let list = Column::with_children(contracts).push(backs).push(none.then(|| note(word("rules.none")))).spacing(8);
        let opened = lists.contracts.iter().find(|of| self.rules.picked == Some(of.number));
        let list = container(list).style(style::card).padding(24).width(Length::FillPortion(2));
        column![top, row![list].push(opened.map(|of| self.rules_opened(of))).spacing(24)].spacing(16).into()
    }

    /// The contract opened: what it holds, what can be done with it, this wallet's name in it, and its rule whole.
    fn rules_opened<'a>(&self, of: &'a Contract) -> Element<'a, Message> {
        let holds = of.holds.iter().map(|sum| self.rules_held(sum).into());
        // A call takes the first of what it holds, and one on its way is not called again.
        let first = of.holds.first().filter(|sum| !sum.waits && self.can("rule-call"));
        let page = column![text(named(of.number)).size(20).font(style::BOLD).color(style::now().head)]
            .push(of.holds.is_empty().then(|| note(word("rules.empty"))))
            .push(Column::with_children(holds).spacing(24))
            .push(
                column![]
                    .push(first.map(|sum| wide("rules.call", Step::Ask(Act::Call(of.number, sum.clone())))))
                    .push(self.can("rule-pay").then(|| wide("rules.pay", Step::Ask(Act::Pay(of.number)))))
                    .push(wide("rules.copy", Step::File(of.number)))
                    .push(note(word("rules.copy.seen")))
                    .spacing(8),
            )
            .push(column![cap("rules.mine"), mono(&of.own)].spacing(8))
            .push(wide("rules.mine.copy", Step::Copy(of.own.clone())))
            .push(column![cap("rules.rule"), mono(&of.rule)].spacing(8))
            .spacing(20);
        container(page).style(style::card).padding(24).width(Length::FillPortion(3)).into()
    }

    /// A form: its fields on the left, and on the right what it would do, with the passphrase and the button.
    fn rules_form<'a>(&'a self, asking: &'a Asking) -> Element<'a, Message> {
        let title = text(word(asking.act.word())).size(20).font(style::BOLD).color(style::now().head);
        let small = |name: String, pressed| button(text(name)).style(style::plain).padding([10, 16]).on_press(pressed);
        let fields = asking.fields.iter().enumerate().map(|(at, (slot, value))| {
            let typed = move |typed| Message::Rules(Step::Typed(at, typed));
            labelled(slot.label(), value, typed, Message::Rules(Step::Yes(false)), |field| field)
        });
        let own = matches!(asking.act, Act::Pay(_) | Act::Call(..)) && !self.items_own().is_empty();
        let with = asking.with.as_ref().map_or_else(|| word("rules.nothing").to_owned(), |(_, of)| self.thing_name(of));
        let with = own.then(|| column![cap("rules.with"), small(with, Message::Rules(Step::With))].spacing(8));
        let ends = word(if asking.ends { "rules.ends" } else { "rules.goes" }).to_owned();
        let ends = matches!(asking.act, Act::Call(..)).then(|| small(ends, Message::Rules(Step::Ends)));
        let words = asking.fields.iter().any(|(slot, _)| matches!(slot, Slot::Set(_) | Slot::Tell(_)));
        let page = column![title];
        let page = match &asking.act {
            Act::Add(read) => page
                .push(note(word("rules.text")))
                .push(small(word("send.paste").to_owned(), Message::Rules(Step::Paste)))
                .push(read.as_ref().map(|read| column![cap("rules.rule"), mono(&read.rule)].spacing(8))),
            Act::Pay(number) => page.push(beneath(named(*number))),
            Act::Call(number, sum) => page.push(beneath(named(*number))).push(self.rules_held(sum)),
            Act::Take(back) => page.push(line("items.what", self.rules_sum(&back.sum))),
        };
        let page = page
            .push(ends)
            .push((!asking.fields.is_empty()).then(|| Column::with_children(fields).spacing(14)))
            .push(words.then(|| note(word("rules.word"))))
            .push(with)
            .spacing(20);
        row![
            container(page).style(style::card).padding(24).width(Length::FillPortion(3)),
            container(self.rules_review(asking)).style(style::card).padding(24).width(Length::FillPortion(2)),
        ]
        .spacing(24)
        .into()
    }

    /// What the form would do, as the wallet says it: each condition of the rule and whether it is met. With one that is
    /// not there is nothing to press.
    fn rules_review<'a>(&'a self, asking: &'a Asking) -> Column<'a, Message> {
        let warned = |said: String| text(said).color(style::now().warn);
        let told = asking.told().and_then(|told| told.as_ref().ok());
        let asked = matches!(asking.act, Act::Pay(_) | Act::Call(..));
        let refused = asking.told().and_then(|told| told.as_ref().err()).or(asking.refused.as_ref());
        let unread = matches!(asking.act, Act::Add(None)) && asking.refused.is_some();
        let wrong = asking.wrong().then(|| warned(word("items.give.private").to_owned()));
        let review = column![cap("send.review")]
            .push(told.filter(|told| !told.needs.is_empty()).map(|told| {
                let needs = told.needs.iter().map(|(says, met)| {
                    let met =
                        if *met { note(word("rules.met")) } else { warned(word("rules.unmet").to_owned()).into() };
                    column![mono(says), met].spacing(4).into()
                });
                column![cap("rules.needs"), Column::with_children(needs).spacing(12)].spacing(12)
            }))
            .push(told.filter(|_| asked).map(|told| {
                let then =
                    told.then.as_ref().map_or_else(|| column![note(word("rules.ends"))], |sum| self.rules_held(sum));
                column![cap("rules.then"), then].spacing(12)
            }))
            .push(
                (!matches!(asking.act, Act::Add(_)))
                    .then(|| line("send.fee", told.map_or_else(|| "\u{2026}".to_owned(), |told| self.nlz(told.fee)))),
            )
            .push(unread.then(|| warned(word("rules.wrong").to_owned())))
            .push(refused.map(why).map(warned))
            .push(wrong);
        let close = button(text(word("items.no"))).style(style::tall).padding([14, 22]);
        let close = (!asking.busy).then(|| close.on_press(Message::Rules(Step::Close)));
        let allowed = told.is_none_or(Told::allowed) && !matches!(asking.act, Act::Add(None));
        let yes = |direct| asking.ready().then_some(Message::Rules(Step::Yes(direct)));
        let field = allowed.then(|| {
            labelled(
                word("send.passphrase"),
                &asking.passphrase,
                |typed| Message::Rules(Step::Passphrase(typed)),
                Message::Rules(Step::Yes(false)),
                |field| field.secure(true).id(FIELD),
            )
        });
        let go = word(if asking.busy { "send.progress" } else { asking.act.word() });
        let go = button(text(go).font(style::BOLD)).style(style::act).padding([14, 24]).on_press_maybe(yes(false));
        // Sent to the node as it is only when the person asks, as with a payment.
        let direct = asking.refused.as_ref().is_some_and(|refusal| Why::of(refusal) == Why::Relays).then(|| {
            let direct = button(text(word("failed.direct"))).style(style::plain).padding([10, 16]);
            column![note(word("failed.direct.note")), direct.on_press_maybe(yes(true))].spacing(8)
        });
        review
            .push(field)
            .push(direct)
            .push(row![space().width(Length::Fill)].push(close).push(allowed.then_some(go)).spacing(12))
            .spacing(20)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::Screen;
    use iced_test::simulator;

    /// The pictures of this: the list with one opened, and the forms.
    pub const SCREENS: [(Screen, &str); 7] = [
        (Screen::Rules, "rules"),
        (Screen::Rules, "rules-none"),
        (Screen::Rules, "rules-add"),
        (Screen::Rules, "rules-pay"),
        (Screen::Rules, "rules-call"),
        (Screen::Rules, "rules-unmet"),
        (Screen::Rules, "rules-take"),
    ];

    const CALLS: [&str; 3] = ["rule-list", "rule-pay", "rule-call"];
    const RULE: &str = "# A thing paid for in parts. The seller puts it in, and the buyer adds a part to it at a time.\n\n\
        state seller:4 buyer:4 part left\n\nneed taken = 1 and goes_on = 1\n\
        need secret = before.buyer and after.left = before.left - 1";
    const OWN: &str = "5f1c44ab2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d85f1c44ab29";
    const PAYEE: &str = "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8";

    /// Two contracts, the first with an NFT its payer can take back at once, and two sums that come back.
    fn lists() -> Lists {
        let other = "77e0ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e8a0177e0ef297114";
        let state = format!(
            r#"[{{"name":"seller","value":"{other}","own":false}},{{"name":"buyer","value":"{OWN}","own":true}},
            {{"name":"left","value":"3","own":false}}]"#
        );
        let thing = r#"{"issuer":"tnlz1q9m2kdw8x0c5v7n3j4h6g2f9d8s7a6p5","marks":"","token":null,"object":"82",
            "nft":{"kind":2,"number":412,"card":"05","from":"files.example"}}"#;
        let rule = RULE.replace('\n', "\\n");
        let held = format!(
            r#"{{"state":{state},"coins":200000000,"thing":{thing},"back":{{"height":5,"own":false}},"paid_in":true,
            "waits":false}}"#
        );
        let one = |number: u64, holds: &str| {
            format!(r#"{{"number":{number},"rule":"{rule}","own":"{OWN}","holds":[{holds}]}}"#)
        };
        let back = |place: u64, height: u64, thing: &str| {
            format!(r#"{{"place":{place},"coins":50000000,"thing":{thing},"height":{height},"waits":false}}"#)
        };
        let ok = format!(
            r#"{{"contracts":[{},{}],"backs":[{},{}]}}"#,
            one(1, &held),
            one(2, ""),
            back(21, 5, "null"),
            back(22, 99_999, "{}")
        );
        Lists::read(&rpc::parse(&ok).expect("JSON"))
    }

    fn read(told: &[&str]) -> Read {
        let own = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        let state = own(&["seller", "buyer", "left"]);
        Read { text: RULE.to_owned(), rule: RULE.to_owned(), state, told: own(told), contract: true }
    }

    fn app() -> App {
        let mut app = App::at(std::env::temp_dir().join("null0z-no-such-folder"));
        (app.screen, app.chain) = (Screen::Rules, Chain::Read(784));
        app.calls.extend(CALLS.map(str::to_owned));
        let _ = app.rules_step(Step::Listed(lists()));
        app
    }

    /// The form of `act` with these slots filled.
    fn typed(act: Act, told: &[&str], fields: &[(Slot, &str)]) -> Asking {
        let mut asking = Asking::new(act, Some(&read(told)));
        for (slot, text) in fields {
            let field = asking.fields.iter_mut().find(|(own, _)| own == slot).expect("a field of the form");
            field.1 = Secret((*text).to_owned());
        }
        asking
    }

    fn call() -> Act {
        Act::Call(1, lists().contracts[0].holds[0].clone())
    }

    fn set(name: &str) -> Slot {
        Slot::Set(name.to_owned())
    }

    /// `asking` with what the wallet says of it, its second condition `met` or not, and a passphrase typed.
    fn priced(mut asking: Asking, met: bool) -> Asking {
        let needs = RULE.lines().filter_map(|line| line.strip_prefix("need ")).zip([true, met]);
        let mut then = lists().contracts[0].holds[0].clone();
        then.back = None;
        let needs = needs.map(|(says, met)| (says.to_owned(), met)).collect();
        let told = Told { fee: 2000, needs, then: Some(then) };
        asking.priced = asking.order().map(|order| (order, Some(Ok(told))));
        asking.passphrase = Secret("typed".to_owned());
        asking
    }

    /// `app` as the picture `name` has it, if it is one of these.
    pub fn drawn(name: &str, mut app: App) -> App {
        if app.screen != Screen::Rules {
            return app;
        }
        app.calls.extend(CALLS.map(str::to_owned));
        app.rules.lists = Some(if name == "rules-none" { Lists::default() } else { lists() });
        app.rules.picked = Some(1);
        let paid =
            [(Slot::Coins, "2"), (Slot::Until, "900"), (set("seller"), "me"), (set("buyer"), OWN), (set("left"), "3")];
        app.rules.asking = match name {
            "rules-add" => Some(Asking::new(Act::Add(Some(read(&[]))), None)),
            "rules-pay" => Some(priced(typed(Act::Pay(2), &[], &paid), true)),
            "rules-call" => Some(priced(typed(call(), &[], &[(Slot::Stays, "3"), (set("left"), "2")]), true)),
            "rules-unmet" => Some(priced(typed(call(), &[], &[(set("left"), "9")]), false)),
            "rules-take" => Some(priced(Asking::new(Act::Take(lists().backs[0].clone()), None), true)),
            _ => None,
        };
        if let Some((_, Some(Ok(told)))) =
            app.rules.asking.as_mut().filter(|_| name == "rules-take").and_then(|asking| asking.priced.as_mut())
        {
            (told.needs, told.then) = (Vec::new(), None);
        }
        app
    }

    #[test]
    fn who_can_take_a_sum_back_and_from_when_stands_on_every_sum() {
        let lists = lists();
        assert_eq!((lists.contracts.len(), lists.contracts[0].rule.as_str()), (2, RULE), "every letter of it");
        let held = &lists.contracts[0].holds[0];
        assert_eq!((held.coins, held.back, held.waits), (200_000_000, Some((5, false)), false));
        assert!(held.state[1].2 && !held.state[0].2, "this wallet's own name");
        assert!(lists.backs[0].sum.thing.is_none() && lists.backs[1].sum.thing.is_some());
        let mut app = app();
        let _ = app.rules_step(Step::Pick(1));
        let mut drawn = simulator(app.view());
        for said in ["rules.payer", "rules.now", "rules.call", "rules.pay"] {
            assert!(drawn.find(word(said)).is_ok(), "{said}");
        }
        assert!(drawn.find(RULE).is_ok() && drawn.find("NFT 412").is_err(), "the thing stands with its coins");
        drop(drawn);
        // That it was paid in is said where the wallet says so, and where it does not, nothing.
        assert!(simulator(app.view()).find(word("rules.paid")).is_ok());
        app.rules.lists.as_mut().expect("read").contracts[0].holds[0].paid_in = false;
        assert!(simulator(app.view()).find(word("rules.paid")).is_err());
        // One that holds nothing has no call.
        let _ = app.rules_step(Step::Pick(2));
        assert!(simulator(app.view()).find(word("rules.call")).is_err());
    }

    #[test]
    fn each_thing_done_is_the_wallets_own_call() {
        let order = |act, told: &[&str], fields: &[(Slot, &str)]| {
            let order = typed(act, told, fields).order()?;
            let said = order.fields.iter().map(|(name, given)| match given {
                Given::Text(text) | Given::Json(text) => format!("{name}={text}"),
                Given::Number(number) => format!("{name}={number}"),
                Given::Yes => (*name).to_owned(),
            });
            Some(format!("{} {}", order.call, said.collect::<Vec<_>>().join(" ")))
        };
        let is = |said: &str| Some(said.to_owned());
        let paid = [
            (Slot::Coins, "2.5"),
            (Slot::Until, "900"),
            (set("seller"), "me"),
            (set("buyer"), "77\"e0"),
            (set("left"), "3"),
        ];
        let words = r#"set={"seller":"me","buyer":"77\"e0","left":"3"}"#;
        assert_eq!(
            order(Act::Pay(2), &[], &paid),
            is(&format!("rule-pay number=2 coins=250000000 height=900 {words}"))
        );
        assert_eq!(order(Act::Pay(2), &[], &paid[..4]), None, "every word is said");
        assert_eq!(order(call(), &[], &[]), is("rule-call number=1"), "what is left empty stays as it is");
        let to = [(Slot::To, PAYEE), (Slot::Paid, "1")];
        let given = format!(r#"to={{"address":"{PAYEE}","coins":100000000}}"#);
        assert_eq!(order(call(), &[], &to), is(&format!("rule-call number=1 {given}")));
        let some = [(Slot::Stays, "0"), (Slot::Holds, "0"), (set("left"), "2")];
        assert_eq!(order(call(), &[], &some), is(r#"rule-call number=1 stays=0 holds=0 set={"left":"2"}"#));
        assert_eq!(order(call(), &[], &to[..1]), None, "whom, and not how much");
        assert_eq!(order(call(), &[], &to[1..]), None, "how much, and not whom");
        assert_eq!(order(call(), &[], &[(Slot::To, "tnlz1q9m2"), (Slot::Paid, "1")]), None, "a public address");
        assert_eq!(order(call(), &["price"], &[]), None, "a word it has to be told");
        let tell = [(Slot::Tell("price".to_owned()), "7")];
        assert_eq!(order(call(), &["price"], &tell), is(r#"rule-call number=1 tell={"price":"7"}"#));
        let mut ending = typed(call(), &[], &[]);
        ending.ends = true;
        assert_eq!(ending.order().map(|order| order.fields.len()), Some(2));
        let back = Asking::new(Act::Take(lists().backs[0].clone()), None).order().expect("whole");
        assert_eq!((back.call, back.fields), ("rule-back", vec![("place", Given::Number(21))]));
        for (contract, call, name) in [(true, "rule-join", "text"), (false, "rule-new", "rule")] {
            let read = Read { contract, ..read(&[]) };
            let order = Asking::new(Act::Add(Some(read)), None).order().expect("whole");
            assert_eq!((order.call, order.fields), (call, vec![(name, Given::Text(RULE.to_owned()))]));
        }
    }

    #[test]
    fn what_goes_with_it_is_one_of_the_wallets_own() {
        let thing = |token: Option<(&str, &str)>| Thing {
            number: None,
            token: token.map(|(amount, name)| (amount.to_owned(), name.to_owned())),
            issuer: "tnlz1".to_owned(),
            price: 0,
            private: false,
        };
        let own = [(4, thing(Some(("1.50", "Oars")))), (7, thing(None))];
        let mut asking = typed(call(), &[], &[]);
        let mut fields = Vec::new();
        for _ in 0..3 {
            asking.turn(&own);
            fields.push(asking.order().expect("whole").fields.split_off(1));
        }
        let much = ("much", Given::Text("1.50".to_owned()));
        assert_eq!(fields[0], [("item", Given::Number(4)), much]);
        assert_eq!((&fields[1][..], &fields[2][..]), (&[("item", Given::Number(7))][..], &[][..]));
    }

    #[test]
    fn a_call_the_rule_does_not_allow_has_no_button() {
        for met in [true, false] {
            let mut app = app();
            app.rules.asking = Some(priced(typed(call(), &[], &[(set("left"), "2")]), met));
            assert_eq!(app.rules.asking.as_ref().map(Asking::ready), Some(met));
            let mut drawn = simulator(app.view());
            assert_eq!(drawn.find(word("rules.unmet")).is_ok(), !met);
            assert_eq!(drawn.find(word("send.passphrase").to_uppercase().as_str()).is_ok(), met);
        }
        // Nor one that was changed after the wallet said what it does.
        let mut asking = priced(typed(call(), &[], &[(set("left"), "2")]), true);
        asking.ends = true;
        assert!(!asking.ready() && asking.begun().is_none());
    }

    #[test]
    fn a_rule_is_shown_whole_before_it_is_followed() {
        let mut app = app();
        let _ = app.rules_step(Step::Ask(Act::Add(None)));
        let wrong = Refusal { code: "rule".to_owned(), message: "line 1: no state".to_owned() };
        let _ = app.rules_step(Step::Brought(Err(wrong)));
        assert!(simulator(app.view()).find(word("rules.wrong")).is_ok());
        let _ = app.rules_step(Step::Passphrase(Secret("typed".to_owned())));
        assert!(app.rules.asking.as_ref().is_some_and(|asking| !asking.ready()), "nothing read yet");
        let _ = app.rules_step(Step::Brought(Ok(read(&[]))));
        assert!(simulator(app.view()).find(RULE).is_ok());
        assert!(app.rules.asking.as_ref().is_some_and(Asking::ready));
    }

    #[test]
    fn what_may_have_left_is_not_offered_again_and_the_lock_wipes_the_page() {
        for (code, stays, said) in [
            ("waits", false, "waits.lead"),
            ("node", false, "failed.node.lead"),
            ("passphrase", true, "send.passphrase.wrong"),
        ] {
            let mut app = app();
            app.rules.asking = Some(priced(typed(call(), &[], &[]), true));
            app.rules.asking.as_mut().expect("open").busy = true;
            let _ = app.rules_step(Step::Close);
            app.rules.left();
            assert!(app.at_hand() && app.rules.asking.is_some(), "it stays while the wallet works");
            let refusal = Refusal { code: code.to_owned(), message: String::new() };
            let _ = app.rules_step(Step::Answered(Err(refusal)));
            assert_eq!(app.rules.asking.is_some(), stays, "{code}");
            assert!(simulator(app.view()).find(word(said)).is_ok(), "{code}");
            let _ = app.lock();
            assert!(app.rules.lists.is_none() && app.rules.asking.is_none());
            let _ = app.update(Message::Rules(Step::Listed(lists())));
            assert!(app.rules.lists.is_none(), "no late answer fills it");
        }
    }
}
