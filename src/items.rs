//! The wallet's tokens and NFTs, private and public: their list, one of them, and what is done with it. Of what a maker
//! wrote a token's name shows, and in a frame of its own what an NFT's card says beside its picture; never without the
//! issuer's address, since anyone can name a token NLZ.

use crate::cancel::Why;
use crate::picture::{self, Look, Looked, Pictures};
use crate::wallet::{self, Refusal, Secret, Service, Thing, Value};
use crate::words::said;
use crate::{App, Message, Screen, beneath, cap, icon, labelled, line, note, off, short, style, word};
use iced::widget::{Column, button, column, container, row, space, text};
use iced::{Alignment, Element, Length, Task};
use rpc::Json;
use std::sync::Arc;
use std::time::Duration;

/// The passphrase field's name, by which typing is sent to it.
const FIELD: &str = "items";
/// How many of each list are asked for at a time.
const PART: u64 = 50;
/// The dialog's fields: an address, how much of a token, a price, a memo, an offer's text.
const TO: usize = 0;
const MUCH: usize = 1;
const PRICE: usize = 2;
const MEMO: usize = 3;
const OFFER: usize = 4;

/// Where one of them lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// In a note.
    Private,
    /// At a public address.
    Public,
    /// At a public address, and for sale there.
    Offered,
}

/// A token or an NFT, as the wallet lists it or reads it in an offer.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    held: Held,
    /// What the wallet's calls take: the code of a public one, the place of a private one.
    code: String,
    place: u64,
    /// What it is; its `price` is what it is for sale for, 0 where it is not.
    thing: Thing,
    marks: String,
    /// How much of a private token there is, as a call takes it.
    much: String,
    /// The units in the note beside a private one.
    coins: u64,
    /// Whether a payment on its way holds it.
    waits: bool,
    /// The text of a public offer.
    offer: String,
    /// Who sells it, in a public offer.
    seller: String,
    /// What an NFT says, in hex, by which its picture is known.
    data: String,
    /// Where its files are, or nothing.
    from: String,
}

impl Item {
    fn read(held: Held, json: &Json) -> Self {
        let text = |key| json.get(key).text().unwrap_or_default().to_owned();
        let (mut thing, much) = (wallet::thing(json), text("much"));
        // What the note holds of a token, not what its form was made for.
        if let Some((amount, _)) = thing.token.as_mut().filter(|_| !much.is_empty()) {
            amount.clone_from(&much);
        }
        Self {
            held,
            code: text("item"),
            place: json.get("place").number().unwrap_or(0),
            thing,
            marks: text("marks"),
            much,
            coins: json.get("coins").number().unwrap_or(0),
            waits: matches!(json.get("waits"), Json::Bool(true)),
            offer: text("offer"),
            seller: text("seller"),
            data: text("object"),
            from: json.get("nft").get("from").text().unwrap_or_default().to_owned(),
        }
    }

    /// Whether the wallet knows what it is: what lies in a note may have to be read first.
    fn known(&self) -> bool {
        !self.thing.issuer.is_empty()
    }

    fn sold(&self) -> bool {
        self.thing.price > 0
    }

    /// Whether `other` is the same one, as the list stands now.
    fn is(&self, other: &Self) -> bool {
        (self.held, &self.code, self.place) == (other.held, &other.code, other.place)
    }

    /// What can be done with it now.
    fn acts(&self) -> &'static [Act] {
        match self.held {
            _ if self.waits || !self.known() => &[],
            Held::Private if self.sold() => &[Act::Back],
            Held::Private => &[Act::Give, Act::Sell, Act::Public],
            // What its issuer can freeze, or keeps public, is never in a note.
            Held::Public if !self.marks.is_empty() => &[Act::Give, Act::Sell],
            Held::Public => &[Act::Give, Act::Sell, Act::Private],
            Held::Offered => &[Act::Back],
        }
    }
}

/// The three lists as one, the private ones first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lists {
    items: Vec<Item>,
    /// Whether the wallet has more than it was asked for.
    more: bool,
}

impl Lists {
    fn read(ok: &Json) -> Self {
        let mut lists = Self::default();
        for (name, held) in [("private", Held::Private), ("items", Held::Public), ("offers", Held::Offered)] {
            // An older wallet has no private ones.
            let Json::List(items) = ok.get(name) else { continue };
            lists.more |= ok.get("of").get(name).number().is_some_and(|of| of > items.len() as u64);
            lists.items.extend(items.iter().map(|item| Item::read(held, item)));
        }
        lists
    }
}

/// What is done with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Give,
    Sell,
    /// Taken back from a sale.
    Back,
    /// Out of a note to a public address.
    Public,
    /// Into a note.
    Private,
    /// Bought from an offer.
    Buy,
}

impl Act {
    fn word(self) -> &'static str {
        match self {
            Self::Give => "items.give",
            Self::Sell => "items.sell",
            Self::Back => "items.back",
            Self::Public => "items.public",
            Self::Private => "items.private",
            Self::Buy => "items.buy",
        }
    }

    /// The wallet's call that does it with one that lies `held`.
    fn call(self, held: Held) -> &'static str {
        let private = held == Held::Private;
        match self {
            Self::Give => ["item-give", "item-pay"][usize::from(private)],
            Self::Sell => ["offer-make", "sale-make"][usize::from(private)],
            Self::Back => ["offer-cancel", "sale-cancel"][usize::from(private)],
            Self::Buy => ["offer-buy", "sale-buy"][usize::from(private)],
            Self::Public => "item-unshield",
            Self::Private => "item-shield",
        }
    }
}

/// A field of a call.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Text(String),
    Number(u64),
    /// An object, as JSON.
    Json(String),
    /// `true`.
    Yes,
}

/// A call to the wallet as the dialog makes it: its fee is asked with the same fields that send it.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub call: &'static str,
    pub fields: Vec<(&'static str, Given)>,
}

impl Order {
    /// The answer to `call` with this order's fields after `first`.
    pub fn ask<'a>(&'a self, service: &Service, call: &str, first: Vec<(&'a str, Value<'a>)>) -> Result<Json, Refusal> {
        let own = self.fields.iter().map(|(name, given)| match given {
            Given::Text(text) => (*name, Value::Text(text)),
            Given::Number(number) => (*name, Value::Number(*number)),
            Given::Json(json) => (*name, Value::Json(json)),
            Given::Yes => (*name, Value::Yes),
        });
        service.ask(call, &first.into_iter().chain(own).collect::<Vec<_>>())
    }

    pub fn fee(&self, service: &Service) -> Result<u64, Refusal> {
        let ok = self.ask(service, "fee", vec![("for", Value::Text(self.call))])?;
        ok.get("fee").number().ok_or_else(|| Refusal { code: String::new(), message: word("error.ended").to_owned() })
    }

    pub fn send(&self, service: &Service, passphrase: &Secret, direct: bool) -> Result<(), Refusal> {
        let mut first = vec![("passphrase", Value::Text(&passphrase.0))];
        first.extend(direct.then_some(("direct", Value::Yes)));
        self.ask(service, self.call, first).map(|_| ())
    }
}

/// The dialog in which one is given, sold, taken back, moved or bought.
#[derive(Debug)]
pub struct Asking {
    act: Act,
    /// What it is about; in Buy none until the offer is read.
    item: Option<Item>,
    fields: [Secret; 5],
    passphrase: Secret,
    /// The order last priced, and its fee once the wallet has said it.
    priced: Option<(Order, Option<Result<u64, Refusal>>)>,
    /// Why the offer typed could not be read.
    unread: Option<Refusal>,
    /// Whether the wallet is at work on it: until it answers the dialog stays.
    busy: bool,
    /// Why the wallet did not do it when last asked.
    refused: Option<Refusal>,
}

impl Asking {
    fn new(act: Act, item: Option<Item>) -> Self {
        let mut fields: [Secret; 5] = Default::default();
        fields[MUCH] = Secret(item.as_ref().map_or_else(String::new, |item| item.much.clone()));
        Self {
            act,
            item,
            fields,
            passphrase: Secret::default(),
            priced: None,
            unread: None,
            busy: false,
            refused: None,
        }
    }

    /// The fields this dialog asks for, each with its label.
    fn asks(&self) -> Vec<(usize, &'static str)> {
        let private = self.item.as_ref().is_some_and(|item| item.held == Held::Private);
        let part = private && self.item.as_ref().is_some_and(|item| item.thing.token.is_some());
        let much = part.then_some((MUCH, "send.amount"));
        let mut asks = match self.act {
            Act::Buy => vec![(OFFER, "items.offer")],
            Act::Sell => vec![(PRICE, "items.price")],
            Act::Give | Act::Public => vec![(TO, "send.to")],
            Act::Back | Act::Private => return Vec::new(),
        };
        asks.extend(much.filter(|_| self.act != Act::Buy));
        asks.extend((part && self.act == Act::Give).then_some((MEMO, "send.memo")));
        asks.extend((!private && self.act == Act::Sell).then_some((TO, "items.buyer")));
        asks
    }

    /// What is wrong with the address typed, if one is.
    fn wrong(&self) -> Option<&'static str> {
        let to = self.fields[TO].0.trim();
        let item = self.item.as_ref().filter(|_| !to.is_empty() && self.act != Act::Buy)?;
        let private = item.held == Held::Private && self.act == Act::Give;
        let word = if private { "items.give.private" } else { "items.give.public" };
        (wallet::public(to) == private).then_some(word)
    }

    /// The call the dialog makes as it stands; none while something is missing or wrong.
    fn order(&self) -> Option<Order> {
        let item = self.item.as_ref().filter(|_| self.wrong().is_none())?;
        let mut fields = match (self.act, item.held) {
            (Act::Buy, _) => vec![("offer", Given::Text(lined(&self.fields[OFFER].0)))],
            (_, Held::Private) => vec![("place", Given::Number(item.place))],
            _ => vec![("item", Given::Text(item.code.clone()))],
        };
        for (at, _) in self.asks() {
            let typed = self.fields[at].0.trim();
            let given = |name| (name, Given::Text(typed.to_owned()));
            match at {
                // The one buyer of an offer is named or not.
                TO if self.act == Act::Sell => fields.extend((!typed.is_empty()).then(|| given("buyer"))),
                MEMO => fields.extend((!typed.is_empty()).then(|| ("memo", Given::Text(self.fields[at].0.clone())))),
                PRICE => fields.push(("price", Given::Number(wallet::units(typed).filter(|price| *price > 0)?))),
                TO | MUCH if typed.is_empty() => return None,
                TO => fields.push(given("to")),
                MUCH => fields.push(given("much")),
                _ => {}
            }
        }
        Some(Order { call: self.act.call(item.held), fields })
    }

    /// Whether the wallet can be asked: the order is priced as it stands, and the passphrase typed.
    fn ready(&self) -> bool {
        let priced = matches!(&self.priced, Some((order, Some(Ok(_)))) if self.order().as_ref() == Some(order));
        priced && !self.busy && !self.passphrase.0.is_empty()
    }

    /// What the wallet is asked with: once, until it answers.
    fn begun(&mut self) -> Option<(Secret, Order)> {
        let order = self.order().filter(|_| self.ready())?;
        (self.busy, self.refused) = (true, None);
        Some((std::mem::take(&mut self.passphrase), order))
    }
}

/// What the page of tokens and NFTs keeps while the wallet is open.
#[derive(Debug, Default)]
pub struct Items {
    lists: Option<Lists>,
    /// How many of each list are shown beyond the first `PART`.
    beyond: u64,
    picked: Option<Item>,
    asking: Option<Asking>,
    /// The pictures of the NFTs that were opened.
    pictures: Pictures,
    /// What came of the last thing done.
    told: Option<String>,
}

/// What the person did on the page or in its dialog, or what the wallet answered.
#[derive(Clone, Debug)]
pub enum Step {
    /// The lists as the wallet has them.
    Listed(Lists),
    /// One opened.
    Pick(Item),
    /// The picture of one asked for.
    Look(Item),
    /// What the NFT with this data shows, if it can be had.
    Looked(String, Option<Look>),
    /// More of each list.
    More,
    /// The offer of one for sale, for the clipboard.
    Copy(Item),
    /// The text of a private sale, and after how many more notes on the chain it has to be copied again.
    Copied(Result<(String, u64), Refusal>),
    /// The dialog opened.
    Ask(Act, Option<Item>),
    /// This wallet's newest public address, for a thing made public.
    Own(String),
    /// A field's text.
    Typed(usize, Secret),
    /// The passphrase as typed.
    Passphrase(Secret),
    /// The fields have rested half a second: the offer is read, or the order priced.
    Rested([Secret; 5]),
    /// What the offer with this text sells.
    Read(Secret, Result<Item, Refusal>),
    /// The fee of this order.
    Priced(Order, Result<u64, Refusal>),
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
                | Self::Looked(..)
                | Self::Own(_)
                | Self::Rested(_)
                | Self::Read(..)
                | Self::Priced(..)
                | Self::Answered(_)
        )
    }
}

/// What a refusal means to the person.
pub fn why(refusal: &Refusal) -> String {
    let known = match (refusal.code.as_str(), Why::of(refusal)) {
        (_, Why::Passphrase) => "send.passphrase.wrong",
        (_, Why::Relays) => "cancel.relays",
        (_, Why::Untaken) => "cancel.untaken",
        ("offer", _) if refusal.message.ends_with("another buyer") => "items.offer.other",
        ("offer", _) => "items.offer.wrong",
        ("unknown", _) => "items.offer.unknown",
        ("gone", _) => "items.offer.gone",
        ("item", _) => "items.held",
        ("funds", _) => "send.error.funds",
        ("moving", _) => "send.error.pools",
        _ => return refusal.message.clone(),
    };
    word(known).to_owned()
}

/// The text of an offer in the lines its seller's wallet wrote: a field of one line drops the breaks of one pasted in,
/// and what carried it here may have made spaces of them.
fn lined(typed: &str) -> String {
    let joined: String = typed.lines().collect();
    let parted =
        ["seller: ", "key: ", "made: "].iter().fold(joined, |text, name| text.replace(name, &format!("\n{name}")));
    parted.lines().map(str::trim).collect::<Vec<_>>().join("\n")
}

/// What the offer `text` sells, a private sale's or a public one's.
fn offered(service: &Service, text: &str) -> Result<Item, Refusal> {
    let offer = [("offer", Value::Text(text))];
    let private = service.ask("sale-read", &offer).map(|sale| Item::read(Held::Private, &sale));
    private.or_else(|_| service.ask("offer-read", &offer).map(|lot| Item::read(Held::Offered, &lot)))
}

impl App {
    /// Reads the three lists.
    pub fn items_read(&self) -> Task<Message> {
        let Some(service) = self.service.clone().filter(|_| self.can("items")) else { return Task::none() };
        let count = PART + self.items.beyond;
        let read = move || service.ask("items", &[("from", Value::Number(0)), ("count", Value::Number(count))]);
        Task::perform(off(read), |read| match read {
            Ok(ok) => Message::Items(Step::Listed(Lists::read(&ok))),
            Err(refusal) => Message::Refused(refusal),
        })
    }

    /// Goes on with the page of tokens and NFTs.
    pub fn items_step(&mut self, step: Step) -> Task<Message> {
        match (step, &mut self.items.asking) {
            (Step::Listed(lists), asking) => {
                // What was opened stays open as it now stands.
                let now = |was: &Item| lists.items.iter().find(|item| item.is(was)).cloned();
                self.items.picked = self.items.picked.as_ref().and_then(now);
                self.items.lists = Some(lists);
                // What the wallet refused before this block it may allow now.
                if let Some(asking) = asking
                    && matches!(asking.priced, Some((_, Some(Err(_)))))
                {
                    asking.priced = None;
                    return self.items_rest();
                }
            }
            (Step::Pick(item), None) => (self.items.picked, self.items.told) = (Some(item), None),
            // The maker's address learns that someone looks, so nothing is asked of it before the button that names it.
            (Step::Look(item), None) => return self.items_look(item),
            (Step::Looked(data, look), _) => self.items.pictures.had(&data, look),
            (Step::More, None) => {
                self.items.beyond += PART;
                return self.items_read();
            }
            (Step::Copy(item), None) => return self.items_copy(item),
            (Step::Copied(Ok((offer, lacks))), None) => {
                let again = || said("items.copy.lacks", &[("n", &lacks.to_string())]);
                self.items.told = Some(if lacks == 0 { word("items.copied").to_owned() } else { again() });
                return iced::clipboard::write(offer);
            }
            (Step::Copied(Err(refusal)), None) => {
                // The wallet has the text once a block holds the sale.
                let waits = refusal.code == "item";
                self.items.told = Some(if waits { word("items.copy.wait").to_owned() } else { why(&refusal) });
            }
            (Step::Ask(act, item), none @ None) => {
                *none = Some(Asking::new(act, item));
                self.items.told = None;
                let Some(service) = self.service.clone().filter(|_| act == Act::Public) else {
                    return self.items_rest();
                };
                let own = move || wallet::newest(&service).map_or_else(|_| String::new(), |(_, public)| public);
                return Task::perform(off(own), |own| Message::Items(Step::Own(own)));
            }
            (Step::Own(own), Some(asking)) if asking.act == Act::Public && asking.fields[TO].0.is_empty() => {
                asking.fields[TO] = Secret(own);
                return self.items_rest();
            }
            (Step::Typed(at, typed), Some(asking)) if !asking.busy && at < asking.fields.len() => {
                asking.fields[at] = typed;
                if at == OFFER {
                    (asking.item, asking.unread) = (None, None);
                }
                return self.items_rest();
            }
            (Step::Passphrase(typed), Some(asking)) if !asking.busy => asking.passphrase = typed,
            (Step::Rested(stood), Some(_)) => return self.items_rested(&stood),
            (Step::Read(offer, read), Some(asking)) if asking.fields[OFFER] == offer => {
                match read {
                    // Nobody pays for what the wallet cannot name.
                    Ok(item) if !item.known() => {
                        asking.unread = Some(Refusal { code: "unknown".to_owned(), message: String::new() });
                    }
                    Ok(item) => asking.item = Some(item),
                    Err(refusal) => asking.unread = Some(refusal),
                }
                return self.items_rest();
            }
            (Step::Priced(order, fee), Some(asking)) => {
                if let Some((_, said)) = asking.priced.as_mut().filter(|(priced, _)| *priced == order) {
                    *said = Some(fee);
                }
            }
            (Step::Yes(direct), Some(asking)) => {
                let Some(service) = self.service.as_ref().map(Arc::clone) else { return Task::none() };
                let Some((passphrase, order)) = asking.begun() else { return Task::none() };
                let sent = move || order.send(&service, &passphrase, direct);
                return Task::perform(off(sent), |answer| Message::Items(Step::Answered(answer)));
            }
            (Step::Answered(answer), Some(asking)) => {
                asking.busy = false;
                // One that may have left is not offered again: Activity shows what becomes of it.
                let told = match answer.as_ref().map_err(|refusal| refusal.code.as_str()) {
                    Ok(()) => "sent.lead",
                    Err("waits") => "waits.lead",
                    Err("node" | "ended") => "failed.node.lead",
                    Err(_) => {
                        asking.refused = answer.err();
                        return Task::none();
                    }
                };
                (self.items.asking, self.items.told) = (None, Some(word(told).to_owned()));
                return self.reads(self.screen);
            }
            (Step::Close, Some(asking)) if !asking.busy => self.items.asking = None,
            _ => {}
        }
        Task::none()
    }

    /// Has the picture of `item` fetched and drawn, unless it is here or on its way.
    fn items_look(&mut self, item: Item) -> Task<Message> {
        if item.from.is_empty() || !self.items.pictures.asks(&item.data) {
            return Task::none();
        }
        let look = move || {
            let look = picture::look(&item.data, &item.from);
            (item.data, look)
        };
        Task::perform(off(look), |(data, look)| Message::Items(Step::Looked(data, look)))
    }

    /// Half a second on, reads the offer or prices the order if the fields still stand as now: typing does not run the
    /// wallet at each key.
    fn items_rest(&self) -> Task<Message> {
        let Some(asking) = &self.items.asking else { return Task::none() };
        let stands = asking.fields.clone();
        Task::perform(off(|| std::thread::sleep(Duration::from_millis(500))), move |()| {
            Message::Items(Step::Rested(stands.clone()))
        })
    }

    fn items_rested(&mut self, stood: &[Secret; 5]) -> Task<Message> {
        let (Some(service), Some(asking)) = (self.service.clone(), &mut self.items.asking) else {
            return Task::none();
        };
        if *stood != asking.fields {
            return Task::none();
        }
        let offer = asking.fields[OFFER].clone();
        if asking.act == Act::Buy && asking.item.is_none() {
            if offer.0.trim().is_empty() || asking.unread.is_some() {
                return Task::none();
            }
            let read = move || {
                let read = offered(&service, &lined(&offer.0));
                (offer, read)
            };
            return Task::perform(off(read), |(offer, read)| Message::Items(Step::Read(offer, read)));
        }
        let Some(order) = asking.order() else { return Task::none() };
        if asking.priced.as_ref().is_some_and(|(priced, _)| *priced == order) {
            return Task::none();
        }
        asking.priced = Some((order.clone(), None));
        let priced = move || {
            let fee = order.fee(&service);
            (order, fee)
        };
        Task::perform(off(priced), |(order, fee)| Message::Items(Step::Priced(order, fee)))
    }

    /// Asks for the offer of `item`: a public one's text is in the list, a private one's the wallet writes.
    fn items_copy(&self, item: Item) -> Task<Message> {
        if item.held != Held::Private {
            return Task::done(Message::Items(Step::Copied(Ok((item.offer, 0)))));
        }
        let Some(service) = self.service.clone() else { return Task::none() };
        let file = move || {
            let ok = service.ask("sale-file", &[("place", Value::Number(item.place))])?;
            let offer = ok.get("offer").text().unwrap_or_default().to_owned();
            Ok((offer, ok.get("lacks").number().unwrap_or(0)))
        };
        Task::perform(off(file), |file| Message::Items(Step::Copied(file)))
    }

    /// What `item` is: how much of a token and its name, or an NFT by its number.
    fn item_name(&self, item: &Item) -> String {
        self.thing_name(&item.thing)
    }

    /// The private ones that can go with a payment into a contract: each its place and what it is.
    pub fn items_own(&self) -> Vec<(u64, Thing)> {
        let own = self.items.lists.iter().flat_map(|lists| &lists.items);
        let own = own.filter(|item| item.held == Held::Private && !item.waits && !item.sold() && item.known());
        own.map(|item| (item.place, item.thing.clone())).collect()
    }

    /// What `thing` is, by its number or how much of a token there is.
    pub fn thing_name(&self, thing: &Thing) -> String {
        match (&thing.token, thing.number) {
            _ if thing.issuer.is_empty() => word("items.unknown").to_owned(),
            (Some(token), _) => self.of_token(token),
            (None, Some(number)) => said("activity.thing.nft", &[("number", &number.to_string())]),
            (None, None) => word("items.nft").to_owned(),
        }
    }

    /// The page: the lists on the left, the one opened on the right.
    pub fn items_page(&self) -> Element<'_, Message> {
        let told = self.items.told.as_ref().map(|told| text(told.clone()).color(style::now().ink));
        let buy = button(text(word("items.buy"))).style(style::plain).padding([10, 16]);
        let buy = (self.can("offer-read") || self.can("sale-read"))
            .then(|| buy.on_press(Message::Items(Step::Ask(Act::Buy, None))));
        let top = row![container(column![].push(told)).width(Length::Fill)].push(buy).spacing(24);
        let Some(lists) = &self.items.lists else {
            return column![top, note(word("activity.reading"))].spacing(16).into();
        };
        let group = |(held, name): (Held, &'static str)| {
            let rows: Vec<_> =
                lists.items.iter().filter(|item| item.held == held).map(|item| self.item_row(item)).collect();
            (!rows.is_empty())
                .then(|| column![container(cap(name)).padding([0, 12]), Column::with_children(rows)].spacing(8))
        };
        let mut list = column![].spacing(24);
        for kind in
            [(Held::Private, "balance.private"), (Held::Public, "balance.public"), (Held::Offered, "items.offers")]
        {
            list = list.push(group(kind));
        }
        let list = list.push(lists.items.is_empty().then(|| note(word("items.none")))).push(lists.more.then(|| {
            button(text(word("items.more"))).style(style::plain).padding([10, 16]).on_press(Message::Items(Step::More))
        }));
        let opened = self.items.picked.as_ref().map(|item| self.item_opened(item));
        let list = container(list).style(style::card).padding(24).width(Length::FillPortion(5));
        column![top, row![list].push(opened).spacing(24)].spacing(16).into()
    }

    fn item_row<'a>(&'a self, item: &'a Item) -> Element<'a, Message> {
        let ring = || container(icon("card", 18.0, style::now().dim)).style(style::ring).center_x(40).center_y(40);
        let small = self.items.pictures.small(&item.data).unwrap_or_else(|| ring().into());
        let mut under = Vec::new();
        under.extend(item.known().then(|| short(&item.thing.issuer)));
        under.extend((!item.marks.is_empty()).then(|| item.marks.clone()));
        let stands = if item.waits {
            word("activity.state.waiting").to_owned()
        } else if item.sold() {
            said("items.for", &[("price", &self.amount(wallet::coins(item.thing.price)))])
        } else {
            String::new()
        };
        let named = column![text(self.item_name(item))]
            .push((!under.is_empty()).then(|| beneath(under.join(" \u{b7} "))))
            .width(Length::Fill);
        let picked = self.items.picked.as_ref().is_some_and(|picked| picked.is(item));
        button(row![small, named, beneath(stands)].spacing(12).align_y(Alignment::Center))
            .style(style::nav(picked))
            .padding([10, 12])
            .width(Length::Fill)
            .on_press(Message::Items(Step::Pick(item.clone())))
            .into()
    }

    /// The one opened: what the wallet knows of it, and the buttons for what can be done with it now.
    fn item_opened<'a>(&'a self, item: &'a Item) -> Element<'a, Message> {
        let held = match item.held {
            Held::Private => "balance.private",
            Held::Public => "balance.public",
            Held::Offered => "items.offers",
        };
        let name = text(self.item_name(item)).size(20).font(style::BOLD).color(style::now().head);
        let page = column![name]
            .push(self.item_lines(item))
            // Under whose it is: no words of the maker's, however long, push that off the page.
            .push(self.item_picture(item))
            .push(line("activity.detail.into", word(held).to_owned()))
            .push((item.held == Held::Private).then(|| line("items.beside", self.nlz(item.coins))))
            .spacing(14);
        let copy = item.sold() && !item.waits && (item.held == Held::Offered || self.can("sale-file"));
        let wide = |name: &'static str, pressed: Step| {
            button(text(word(name)).width(Length::Fill).align_x(Alignment::Center))
                .style(style::plain)
                .padding([10, 16])
                .width(Length::Fill)
                .on_press(Message::Items(pressed))
        };
        let copy = copy.then(|| wide("items.copy", Step::Copy(item.clone())));
        let acts = item.acts().iter().filter(|act| self.can(act.call(item.held)));
        let acts = acts.map(|act| wide(act.word(), Step::Ask(*act, Some(item.clone()))).into());
        let page = page.push(column![].push(copy).push(Column::with_children(acts).spacing(8)).spacing(8));
        container(page).style(style::card).padding(24).width(Length::FillPortion(3)).into()
    }

    /// The picture of an NFT, or the button that has it fetched, which says from where: that site learns someone looks at it.
    fn item_picture<'a>(&'a self, item: &'a Item) -> Option<Element<'a, Message>> {
        let site = item.from.strip_prefix("https://")?.split('/').next()?;
        let looked = self.items.pictures.of(&item.data);
        if let Some(Looked::Had(look)) = looked {
            return Some(look.framed());
        }
        if matches!(looked, Some(Looked::Asked)) {
            return Some(note(word("items.picture.asked")));
        }
        let load = text(said("items.picture.load", &[("site", site)])).wrapping(text::Wrapping::WordOrGlyph);
        let load = button(load.width(Length::Fill).align_x(Alignment::Center))
            .style(style::plain)
            .padding([10, 16])
            .width(Length::Fill)
            .on_press(Message::Items(Step::Look(item.clone())));
        Some(column![].push(looked.map(|_| note(word("items.picture.none")))).push(load).spacing(8).into())
    }

    /// What it is, whose, its marks and its price: the wallet's own lines, with no word of the maker's but a token's name.
    fn item_lines<'a>(&'a self, item: &'a Item) -> Column<'a, Message> {
        let whose = |name: &'static str, address: &str| column![cap(name), beneath(address.to_owned())].spacing(6);
        column![]
            .push(item.known().then(|| whose("activity.issuer", &item.thing.issuer)))
            .push((!item.marks.is_empty()).then(|| line("items.marks", item.marks.clone())))
            .push(item.sold().then(|| line("items.price", self.nlz(item.thing.price))))
            .push((!item.seller.is_empty()).then(|| whose("items.seller", &item.seller)))
            .spacing(14)
    }

    /// The dialog of the page, if one is open.
    pub fn items_dialog(&self) -> Option<Element<'_, Message>> {
        self.items.asking.as_ref().filter(|_| self.screen == Screen::Items).map(|asking| self.items_asking(asking))
    }

    fn items_asking<'a>(&'a self, asking: &'a Asking) -> Element<'a, Message> {
        let close = Message::Items(Step::Close);
        let warned = |said: String| text(said).color(style::now().warn);
        let title = text(word(asking.act.word())).size(20).font(style::BOLD).color(style::now().head);
        let x = button(icon("x", 18.0, style::now().ink)).style(style::inside).width(40).height(40).padding(10);
        let x = (!asking.busy).then(|| x.on_press(close.clone()));
        let fields = asking.asks().into_iter().map(|(at, name)| {
            let typed = move |typed| Message::Items(Step::Typed(at, typed));
            labelled(word(name), &asking.fields[at], typed, Message::Items(Step::Yes(false)), |field| field)
        });
        // An offer stands above what it sells, the other fields under it.
        let fields = (!asking.asks().is_empty()).then(|| Column::with_children(fields).spacing(14));
        let (above, under) = if asking.act == Act::Buy { (fields, None) } else { (None, fields) };
        let private = asking.item.as_ref().is_some_and(|item| item.held == Held::Private);
        let seen = match asking.act {
            Act::Sell if private => Some("items.sell.private"),
            Act::Sell if !asking.fields[TO].0.trim().is_empty() => Some("items.sell.named"),
            Act::Sell => Some("items.sell.public"),
            Act::Public => Some("items.public.seen"),
            _ => None,
        };
        let priced = asking.priced.as_ref().and_then(|(_, fee)| fee.as_ref());
        let fee = match priced {
            Some(Ok(fee)) => self.nlz(*fee),
            _ => "\u{2026}".to_owned(),
        };
        let wrong = asking.wrong().map(|wrong| word(wrong).to_owned());
        let wrong = wrong.or_else(|| asking.unread.as_ref().map(why));
        let wrong = wrong.or_else(|| priced.and_then(|fee| fee.as_ref().err()).map(why));
        let field = labelled(
            word("send.passphrase"),
            &asking.passphrase,
            |typed| Message::Items(Step::Passphrase(typed)),
            Message::Items(Step::Yes(false)),
            |field| field.secure(true).id(FIELD),
        );
        let yes = |direct| Message::Items(Step::Yes(direct));
        let go = button(text(word(if asking.busy { "send.progress" } else { asking.act.word() })).font(style::BOLD))
            .style(style::act)
            .padding([14, 24])
            .on_press_maybe(asking.ready().then(|| yes(false)));
        let no = button(text(word("items.no"))).style(style::tall).padding([14, 22]);
        // Sent to the node as it is only when the person asks, as with a payment.
        let direct = asking.refused.as_ref().is_some_and(|refusal| Why::of(refusal) == Why::Relays).then(|| {
            let direct = button(text(word("failed.direct"))).style(style::plain).padding([10, 16]);
            column![note(word("failed.direct.note")), direct.on_press_maybe(asking.ready().then(|| yes(true)))]
                .spacing(8)
        });
        let page = column![row![title.width(Length::Fill)].push(x).align_y(Alignment::Center)]
            .push(above)
            .push(asking.item.as_ref().map(|item| line("items.what", self.item_name(item))))
            .push(asking.item.as_ref().map(|item| self.item_lines(item)))
            .push(under)
            .push(seen.map(|seen| note(word(seen))))
            .push(wrong.map(warned))
            .push(asking.order().map(|_| line("send.fee", fee)))
            .push(column![field].push(asking.refused.as_ref().map(why).map(warned)).spacing(8))
            .push(direct)
            .push(
                row![space().width(Length::Fill)].push((!asking.busy).then(|| no.on_press(close))).push(go).spacing(12),
            )
            .spacing(16);
        container(page).style(style::dialog).padding(28).max_width(544).into()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use iced_test::simulator;

    /// The pictures of this: the page with one opened, and the dialogs.
    pub const SCREENS: [(Screen, &str); 11] = [
        (Screen::Items, "items"),
        (Screen::Items, "items-picture"),
        (Screen::Items, "items-picture-long"),
        (Screen::Items, "items-picture-load"),
        (Screen::Items, "items-picture-none"),
        (Screen::Items, "items-none"),
        (Screen::Items, "items-sold"),
        (Screen::Items, "items-give"),
        (Screen::Items, "items-public"),
        (Screen::Items, "items-sell"),
        (Screen::Items, "items-buy"),
    ];

    const MAKER: &str = "tnlz1q9m2kdw8x0c5v7n3j4h6g2f9d8s7a6p5r4t3y2w1z0q9m8n7b6v5c4x3x7qa";
    /// Every call of the page.
    const CALLS: [&str; 15] = [
        "items",
        "item-give",
        "offer-make",
        "offer-buy",
        "offer-cancel",
        "offer-read",
        "item-shield",
        "item-pay",
        "item-unshield",
        "sale-make",
        "sale-file",
        "sale-read",
        "sale-buy",
        "sale-cancel",
        "fee",
    ];

    fn lists() -> Lists {
        let own = |marks: &str| format!(r#""issuer":"{MAKER}","marks":"{marks}""#);
        let oars = r#""token":{"name":"Oars","amount":"240"},"object":null,"nft":null"#;
        let nft = |n: u64| {
            let is = format!(r#"{{"kind":2,"number":{n},"card":"05","from":"https://files.example/boats/"}}"#);
            format!(r#""token":null,"object":"82{n:04x}","nft":{is}"#)
        };
        let private = |place: u64, price: &str, rest: &str| {
            format!(
                r#"{{"place":{place},"coins":90000,"much":"1.50","price":{price},"height":43,"waits":false{rest}}}"#
            )
        };
        let private = [
            private(4, "null", &format!(",{},{oars}", own(""))),
            private(7, "500000000", &format!(",{},{}", own(""), nft(412))),
            private(9, "null", ""),
        ]
        .join(",");
        let open = |code: &str, marks: &str, waits: bool, what: &str| {
            format!(r#"{{"item":"{code}","holds":1000,{},{what},"height":40,"waits":{waits}"#, own(marks))
        };
        let items = [
            open("ab:0", "", false, &nft(97)) + "}",
            open("ab:1", "Freezable, Public only", false, oars) + "}",
            open("ab:2", "", true, &nft(8)) + "}",
        ]
        .join(",");
        let offer = open("ab:3", "", false, &nft(31))
            + &format!(r#","price":300000000,"seller":"{MAKER}","buyer":null,"offer":"the public offer"}}"#);
        let of = r#"{"items":3,"offers":1,"private":80}"#;
        let ok = format!(r#"{{"items":[{items}],"offers":[{offer}],"private":[{private}],"of":{of}}}"#);
        Lists::read(&rpc::parse(&ok).expect("JSON"))
    }

    fn app() -> App {
        let mut app = App::at(std::env::temp_dir().join("null0z-no-such-folder"));
        app.screen = Screen::Items;
        app.calls.extend(CALLS.map(str::to_owned));
        let _ = app.items_step(Step::Listed(lists()));
        app
    }

    /// The one whose code or place is this.
    fn one(code: &str) -> Item {
        let is = |item: &Item| item.code == code || item.code.is_empty() && item.place.to_string() == code;
        lists().items.into_iter().find(is).expect("listed")
    }

    fn typed(act: Act, item: Option<Item>, fields: &[(usize, &str)]) -> Asking {
        let mut asking = Asking::new(act, item);
        for (at, text) in fields {
            asking.fields[*at] = Secret((*text).to_owned());
        }
        asking
    }

    /// `asking` with the fee said and a passphrase typed.
    fn priced(mut asking: Asking) -> Asking {
        asking.priced = asking.order().map(|order| (order, Some(Ok(3000))));
        asking.passphrase = Secret("typed".to_owned());
        asking
    }

    /// `app` as the picture `name` has it, if it is one of these.
    pub fn drawn(name: &str, mut app: App) -> App {
        if app.screen != Screen::Items {
            return app;
        }
        app.calls.extend(CALLS.map(str::to_owned));
        app.items.lists = Some(if name == "items-none" { Lists::default() } else { lists() });
        app.items.picked = match name {
            "items-none" => None,
            "items-sold" | "items-picture-load" => Some(one("7")),
            "items-picture" | "items-picture-long" => Some(one("ab:0")),
            "items-picture-none" => Some(one("ab:3")),
            _ => Some(one("4")),
        };
        let look = if name == "items-picture-long" { picture::tests::told() } else { picture::tests::boat() };
        for (code, look) in [("ab:0", Some(look)), ("ab:3", None)] {
            let data = one(code).data;
            if name.starts_with("items-picture") && app.items.pictures.asks(&data) {
                app.items.pictures.had(&data, look);
            }
        }
        app.items.told = (name == "items-sold").then(|| said("items.copy.lacks", &[("n", "120")]));
        let private = "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8";
        app.items.asking = match name {
            "items-give" => Some(typed(Act::Give, Some(one("4")), &[(TO, private), (MEMO, "For the boat")])),
            "items-public" => Some(typed(Act::Public, Some(one("4")), &[(TO, MAKER)])),
            "items-sell" => Some(typed(Act::Sell, Some(one("ab:0")), &[(PRICE, "2.5"), (TO, private)])),
            "items-buy" => Some(typed(Act::Buy, Some(one("7")), &[(OFFER, "the text of an offer")])),
            _ => None,
        }
        .map(priced);
        app
    }

    #[test]
    fn the_lists_are_read_from_the_services_answer() {
        let lists = lists();
        assert_eq!((lists.items.len(), lists.more), (7, true), "80 private ones, 3 of them here");
        let oars = one("4");
        assert_eq!((oars.held, oars.coins, oars.sold()), (Held::Private, 90_000, false));
        assert_eq!(oars.thing.token, Some(("1.50".to_owned(), "Oars".to_owned())), "what the note holds of it");
        assert!(!one("9").known() && one("ab:2").waits && one("ab:3").offer == "the public offer");
        assert_eq!(
            Lists::read(&rpc::parse(r#"{"items":[],"offers":[],"of":{"items":0,"offers":0}}"#).unwrap()),
            Lists::default()
        );
    }

    #[test]
    fn one_offers_what_can_be_done_with_it_and_no_more() {
        for (code, acts) in [
            ("4", &[Act::Give, Act::Sell, Act::Public][..]),
            ("7", &[Act::Back]),
            ("9", &[]),
            ("ab:0", &[Act::Give, Act::Sell, Act::Private]),
            ("ab:1", &[Act::Give, Act::Sell]),
            ("ab:2", &[]),
            ("ab:3", &[Act::Back]),
        ] {
            let mut app = app();
            let _ = app.items_step(Step::Pick(one(code)));
            let mut drawn = simulator(app.view());
            for act in [Act::Give, Act::Sell, Act::Public, Act::Private, Act::Back] {
                assert_eq!(drawn.find(word(act.word())).is_ok(), acts.contains(&act), "{code} {act:?}");
            }
            assert_eq!(drawn.find(word("items.copy")).is_ok(), ["7", "ab:3"].contains(&code), "{code}");
        }
        // A wallet program without the private calls has no button for them.
        let mut app = app();
        app.calls.retain(|call| call != "item-shield");
        let _ = app.items_step(Step::Pick(one("ab:0")));
        assert!(simulator(app.view()).find(word("items.private")).is_err());
    }

    #[test]
    fn a_makers_address_is_asked_by_its_button_alone() {
        // One held in private, one in public and one for sale.
        for code in ["7", "ab:0", "ab:3"] {
            let (mut app, item) = (app(), one(code));
            let _ = app.items_step(Step::Pick(item.clone()));
            assert!(app.items.pictures.of(&item.data).is_none(), "{code} is opened and nothing asked for");
            let site = item.from.split('/').nth(2).unwrap();
            let load = said("items.picture.load", &[("site", site)]);
            assert!(simulator(app.view()).find(load.as_str()).is_ok(), "{code}");
            let _ = app.items_step(Step::Look(item.clone()));
            assert!(matches!(app.items.pictures.of(&item.data), Some(Looked::Asked)), "{code}");
        }
    }

    #[test]
    fn each_thing_done_is_the_wallets_own_call() {
        let (secret, open) = ("nlzt0sab", MAKER);
        let order = |act, code: &str, fields: &[(usize, &str)]| {
            let order = typed(act, Some(one(code)), fields).order()?;
            let said = order.fields.iter().map(|(name, given)| match given {
                Given::Text(text) => format!("{name}={text}"),
                Given::Number(number) => format!("{name}={number}"),
                Given::Json(json) => format!("{name}={json}"),
                Given::Yes => (*name).to_owned(),
            });
            Some(format!("{} {}", order.call, said.collect::<Vec<_>>().join(" ")))
        };
        let is = |said: String| Some(said);
        let paid = [(TO, secret), (MUCH, "0.5"), (MEMO, "hi")];
        assert_eq!(order(Act::Give, "4", &paid), is(format!("item-pay place=4 to={secret} much=0.5 memo=hi")));
        assert_eq!(order(Act::Give, "ab:0", &[(TO, open)]), is(format!("item-give item=ab:0 to={open}")));
        assert_eq!(order(Act::Public, "4", &[(TO, open)]), is(format!("item-unshield place=4 to={open} much=1.50")));
        assert_eq!(order(Act::Private, "ab:0", &[]), is("item-shield item=ab:0".to_owned()));
        assert_eq!(
            order(Act::Sell, "4", &[(PRICE, "2.5")]),
            is("sale-make place=4 price=250000000 much=1.50".to_owned())
        );
        assert_eq!(order(Act::Sell, "ab:0", &[(PRICE, "2.5")]), is("offer-make item=ab:0 price=250000000".to_owned()));
        let named = [(PRICE, "2.5"), (TO, open)];
        assert_eq!(order(Act::Sell, "ab:0", &named), is(format!("offer-make item=ab:0 price=250000000 buyer={open}")));
        assert_eq!(order(Act::Back, "7", &[]), is("sale-cancel place=7".to_owned()));
        assert_eq!(order(Act::Back, "ab:3", &[]), is("offer-cancel item=ab:3".to_owned()));
        assert_eq!(order(Act::Buy, "7", &[(OFFER, " text ")]), is("sale-buy offer=text".to_owned()));
        assert_eq!(order(Act::Buy, "ab:3", &[(OFFER, "text")]), is("offer-buy offer=text".to_owned()));
        // A private one goes to a private address, a public one to a public one, and nothing is for sale for nothing.
        for (act, code, fields) in [
            (Act::Give, "4", [(TO, open)]),
            (Act::Give, "ab:0", [(TO, secret)]),
            (Act::Public, "4", [(TO, secret)]),
            (Act::Give, "4", [(TO, "")]),
            (Act::Sell, "4", [(PRICE, "0")]),
            (Act::Sell, "4", [(PRICE, "")]),
        ] {
            assert_eq!(order(act, code, &fields), None, "{act:?} {code} {fields:?}");
        }
        assert_eq!(typed(Act::Buy, None, &[(OFFER, "text")]).order(), None, "an offer not read yet");
        // A public offer has four lines, and is the same one with and without their breaks.
        let offer = "null0z offer 1\nseller: tnlz1q\nkey: ab\nmade: cd";
        for pasted in
            [offer.to_owned(), offer.replace('\n', ""), offer.replace('\n', " "), offer.replace('\n', "\r\n") + "\r\n"]
        {
            assert_eq!(super::lined(&pasted), offer, "{pasted:?}");
        }
    }

    #[test]
    fn nothing_is_sent_before_its_fee_is_shown_and_then_once() {
        let mut asking = priced(typed(Act::Give, Some(one("ab:0")), &[(TO, MAKER)]));
        assert!(asking.ready());
        asking.fields[TO] = Secret(format!("{MAKER}q"));
        assert!(!asking.ready(), "another address than the one priced");
        asking.fields[TO] = Secret(MAKER.to_owned());
        let order = asking.order().expect("whole");
        assert_eq!(asking.begun(), Some((Secret("typed".to_owned()), order)));
        assert!(asking.busy && asking.passphrase.0.is_empty());
        asking.passphrase = Secret("typed".to_owned());
        assert_eq!(asking.begun(), None, "Enter again while it works");
    }

    #[test]
    fn an_offer_changed_after_it_was_read_is_read_again() {
        let mut app = app();
        let _ = app.items_step(Step::Ask(Act::Buy, None));
        let _ = app.items_step(Step::Typed(OFFER, Secret("one".to_owned())));
        let _ = app.items_step(Step::Read(Secret("another".to_owned()), Ok(one("7"))));
        assert_eq!(app.items.asking.as_ref().and_then(Asking::order), None, "what another text sells");
        let _ = app.items_step(Step::Read(Secret("one".to_owned()), Ok(one("7"))));
        assert!(app.items.asking.as_ref().and_then(Asking::order).is_some());
        assert!(simulator(app.view()).find("NFT 412").is_ok(), "what it sells is shown");
        let _ = app.items_step(Step::Typed(OFFER, Secret("one more".to_owned())));
        assert_eq!(app.items.asking.as_ref().and_then(Asking::order), None);
    }

    #[test]
    fn an_offer_of_what_the_wallet_cannot_name_is_not_bought() {
        let mut app = app();
        let _ = app.items_step(Step::Ask(Act::Buy, None));
        let _ = app.items_step(Step::Typed(OFFER, Secret("one".to_owned())));
        let _ = app.items_step(Step::Read(Secret("one".to_owned()), Ok(one("9"))));
        let asking = app.items.asking.as_ref().expect("open");
        assert!(asking.item.is_none() && asking.order().is_none());
        assert!(simulator(app.view()).find(word("items.offer.unknown")).is_ok());
    }

    #[test]
    fn what_may_have_left_is_not_offered_again() {
        for (code, stays, said) in [
            ("waits", false, "waits.lead"),
            ("node", false, "failed.node.lead"),
            ("passphrase", true, "send.passphrase.wrong"),
            ("relays", true, "cancel.relays"),
            ("gone", true, "items.offer.gone"),
        ] {
            let mut app = app();
            app.items.asking = Some(priced(typed(Act::Give, Some(one("ab:0")), &[(TO, MAKER)])));
            app.items.asking.as_mut().expect("open").busy = true;
            let _ = app.items_step(Step::Close);
            assert!(app.items.asking.is_some(), "it stays while the wallet works");
            let refusal = Refusal { code: code.to_owned(), message: String::new() };
            let _ = app.items_step(Step::Answered(Err(refusal)));
            assert_eq!(app.items.asking.is_some(), stays, "{code}");
            assert!(simulator(app.view()).find(word(said)).is_ok(), "{code}");
        }
    }

    #[test]
    fn the_lock_wipes_the_page_and_no_late_answer_fills_it() {
        let mut app = app();
        app.items.asking = Some(priced(typed(Act::Give, Some(one("ab:0")), &[(TO, MAKER)])));
        assert!(app.at_hand(), "a site's request waits its turn");
        let _ = app.lock();
        assert!(app.items.lists.is_none() && app.items.asking.is_none());
        let _ = app.update(Message::Items(Step::Listed(lists())));
        let _ = app.update(Message::Items(Step::Ask(Act::Buy, None)));
        assert!(app.items.lists.is_none() && app.items.asking.is_none());
    }
}
