//! The Null0z desktop app. A wallet first: the first run makes or restores one and seals its 24 words under a
//! passphrase; each run after opens with the passphrase onto Home. It drives the coin's `wallet` program, shipped
//! beside it, on the same folder `start` uses: once open, as `wallet serve`, which holds the wallet so this process
//! keeps no key, and asks the passphrase again for each payment.

// On Windows no console window opens beside the app's own.
#![windows_subsystem = "windows"]

mod aside;
mod cancel;
mod files;
mod help;
mod icon;
mod items;
mod look;
mod node;
mod people;
mod picture;
mod private;
mod relay;
#[cfg(feature = "public-test-network")]
mod remember;
mod rules;
mod running;
mod settings;
mod site;
mod style;
mod tray;
mod wallet;
mod words;

use iced::widget::{
    Column, Row, button, center, column, container, opaque, qr_code, row, scrollable, space, stack, text, text_input,
};
use iced::{Alignment, Element, Length, Task, clipboard, padding};
use icon::icon;
use std::path::PathBuf;
use std::sync::Arc;
use wallet::{Cancel, Chain, Refusal, Secret, Service};
use words::{said, word};

/// The Null0z mark, 64 by 64 RGBA, for the window and the notification area.
const MARK: &[u8] = include_bytes!("../assets/icon.rgba");

fn main() -> iced::Result {
    // A second start shows the running copy's window, hands it a site's link if it was given one, and ends.
    let folder = wallet::folder();
    let link = site::link();
    let Some(alone) = tray::alone(&folder, link.as_deref()) else { return Ok(()) };
    // Before any secret is read or written there. A folder other accounts can still read keeps no passphrase.
    if !private::make(&folder) {
        #[cfg(feature = "public-test-network")]
        let _ = remember::forget(&folder);
    }
    // Made before the window, on the thread whose event loop serves it; handed to the app once.
    let tray = std::cell::Cell::new(Some(tray::Tray::new(MARK, 64, alone, link)));
    iced::application(move || App::boot(folder.clone(), tray.take()), App::update, App::view)
        .title(|_: &App| word("app.title").to_owned())
        .theme(|_: &App| style::theme())
        .settings(settings())
        .subscription(closes)
        // The mark on the title bar, the taskbar and Alt-Tab; the program's own icon, in Explorer, is build.rs's.
        .window(iced::window::Settings {
            size: iced::Size::new(1040.0, 720.0),
            // The first-run pages keep their buttons at the foot without scrolling down to here.
            min_size: Some(iced::Size::new(1040.0, 664.0)),
            icon: iced::window::icon::from_rgba(MARK.to_vec(), 64, 64).ok(),
            // Closing hides the window in the notification area where there is one (`App::close`).
            exit_on_close_request: false,
            ..iced::window::Settings::default()
        })
        .run()
}

/// The app's font and text size, 15: the window's and every test's that draws a screen.
fn settings() -> iced::Settings {
    iced::Settings { default_font: style::SANS, default_text_size: 15.into(), ..iced::Settings::default() }
}

/// The 2,048 words a wallet's 24 are taken from (BIP39's English list), one a line.
const BIP39: &str = include_str!("../assets/bip39.txt");

/// The fields a screen can have: a restored wallet's 24 words.
const FIELDS: usize = 24;

/// The words typed back to show they were written down, counted from one.
const CHECKED: [usize; 3] = [4, 11, 19];
/// The fewest characters a passphrase has, as in `start`. Provisional.
const LEAST: usize = 8;

/// The width of Activity's amounts, the same in every row, so the columns before them line up.
const AMOUNT: f32 = 100.0;
/// The width of the column of states in Activity: the longest, Cancelling, in its frame.
const STATE: f32 = 78.0;

/// What is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Screen {
    /// First run: make a new wallet or restore one.
    Setup,
    /// First run: the new wallet's 24 words, to write down.
    Words,
    /// First run: three of them typed back.
    Check,
    /// First run: a wallet's 24 words typed in.
    Restore,
    /// First run: the passphrase that seals the words.
    Passphrase,
    /// The wallet is locked: the passphrase opens it.
    Locked,
    /// The two balances.
    Home,
    /// This wallet's addresses.
    Receive,
    /// A payment to fill in.
    Send,
    /// A payment being proven and sent.
    Sending,
    /// A payment the node took.
    Sent,
    /// A payment refused.
    Failed,
    /// A move between the balances.
    Move,
    /// The tokens and NFTs, private and public.
    Items,
    /// The private contracts the wallet follows.
    Rules,
    /// What was sent and received.
    Activity,
    /// Run a node: what it is and the choice to start one, or the node running.
    Node,
    /// The miner: its rate, what it found, and its settings.
    Mining,
    /// This computer as a relay.
    Relay,
    /// The app's settings.
    Settings,
    /// Questions and answers, a topic a screen.
    Help,
}

/// Whether amounts show, or dots in their place for someone looking over a shoulder.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Amounts {
    Shown,
    Hidden,
}

impl Amounts {
    /// Hidden if shown, shown if hidden.
    fn other(self) -> Self {
        if self == Self::Shown { Self::Hidden } else { Self::Shown }
    }
}

/// Which of Activity's lines show.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    All,
    In,
    Out,
    Waiting,
}

/// A payment as reviewed: to whom, how much in units, and its memo.
#[derive(Clone, Debug, Default, PartialEq)]
struct Payment {
    to: String,
    amount: u64,
    memo: String,
    /// Paid from the public coins: into the private balance when `to` is empty, a move, else in the open.
    public: bool,
    /// The people paid in the same payment, before `to`: a list, each with a private address.
    others: Vec<wallet::Payee>,
}

impl Payment {
    /// Everyone it pays, in the order they were put down; one person where there is no list.
    fn people(&self) -> Vec<wallet::Payee> {
        let last = wallet::Payee { to: self.to.clone(), amount: self.amount, memo: self.memo.clone() };
        self.others.iter().cloned().chain([last]).collect()
    }

    /// What it pays them together, in units.
    fn total(&self) -> u64 {
        self.others.iter().fold(self.amount, |sum, person| sum.saturating_add(person.amount))
    }

    /// The most fee it can pay.
    fn most(&self) -> u64 {
        if self.public { wallet::PUBLIC_MOST } else { wallet::MOST }
    }

    /// Its lines in Activity until the wallet lists it, one for each person; `moved` says it stays in the wallet.
    fn entries(&self, moved: bool) -> Vec<wallet::Entry> {
        let kind = match (moved, self.to.is_empty()) {
            (_, true) => "activity.kind.shielded",
            (true, false) => "activity.kind.unshielded",
            _ if self.public && wallet::public(&self.to) => "activity.kind.sent_public",
            _ => "activity.kind.sent",
        };
        let entry = |person: wallet::Payee| wallet::Entry {
            id: String::new(),
            kind,
            thing: None,
            amount: person.amount,
            came: false,
            block: None,
            mined: false,
            memo: person.memo,
            relays: None,
            cancel: Cancel::No,
        };
        self.people().into_iter().map(entry).collect()
    }

    /// The balance it lands in.
    fn into(&self) -> &'static str {
        if self.to.is_empty() || !wallet::public(&self.to) { "balance.private" } else { "balance.public" }
    }
}

/// What follows once a node told to stop has ended: nothing more, the node started again, or the app's own end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Off,
    Aside,
    Again,
    Quit,
}

/// What the person did, or what a program answered.
#[derive(Clone, Debug)]
enum Message {
    /// Make a new wallet (`true`) or restore one, on the first screen.
    Chosen(bool),
    /// Go on from a first-run screen.
    Next,
    /// Back to the first-run screen before.
    Back,
    /// The new wallet's words and its birthday.
    Made(Result<(Secret, Option<u64>), String>),
    /// A field's text: its place on the screen and what is in it now.
    Typed(usize, Secret),
    /// The wallet program has checked the restored words.
    Done(Result<(), String>),
    /// The wallet's service, open: the words sealed on the first run, or the passphrase taken.
    Opened(Result<Arc<Service>, String>),
    /// "Open without the passphrase on this computer" turned on (on Locked, for the next Open) or off.
    #[cfg(feature = "public-test-network")]
    Remember(bool),
    /// The dialog that sets this wallet aside for another, opened or closed.
    Another(bool),
    /// Yes in that dialog.
    AnotherGo,
    /// A wallet set aside, chosen on the first screen to be brought back: its folder's name.
    Return(String),
    /// A wallet was set aside or brought back, or why not, and the wallets set aside now.
    Moved(Result<(), String>, Vec<(String, u64)>),
    /// The wallets set aside, newest first, each with the time it was set aside at.
    Asides(Vec<(String, u64)>),
    /// Another screen, from the side list.
    Go(Screen),
    /// The balances in NLZ, private and public, and the older notes that move at the next payment.
    Balance(wallet::Balances),
    /// The older coins are moved, as far as the wallet would.
    Renewed,
    /// Move now: every older coin moved at once.
    MoveNow,
    /// Move now is done, or refused.
    MovedNow(Result<(), Refusal>),
    /// The wallet's first public address.
    Own(String),
    /// The private address and the public one.
    Addresses((String, String)),
    /// The service refused a read.
    Refused(Refusal),
    /// What the service told unasked, and which service told it.
    Event(u64, wallet::Event),
    /// Text for the clipboard.
    Copy(String),
    /// Open the page the releases are on.
    Download,
    /// Forget the passphrase and lock the wallet.
    Lock,
    /// Hide the amounts, or show them again.
    Hide,
    /// The clipboard's text, for the field To.
    Paste,
    /// The whole private balance, less the fee, for the field Amount.
    All,
    /// A second of proving gone.
    Tick,
    /// The service's answer to a payment.
    Paid(Payment, Result<String, Refusal>),
    /// Back to the payment, to change it or send another.
    Change,
    /// A move from the public balance into the private one (`true`), or back.
    Direction(bool),
    /// The person in Send's fields put on the list, and the fields emptied for the next.
    PersonAdd,
    /// The person at this place taken off the list.
    PersonDrop(usize),
    /// Send pays from the public coins (`true`) or the private ones.
    From(bool),
    Ask(Asked),
    /// Activity's lines, read.
    /// Activity, and whether the wallet had read the chain since it was opened when it listed it.
    Listed(Vec<wallet::Entry>, bool),
    /// Which of Activity's lines to show.
    Show(Shown),
    /// An Activity line opened beside the list.
    Pick(usize),
    /// Run a node as a node that mines (`true`) or not.
    Mine(bool),
    /// The dialog that asks what the node should do, opened or closed.
    Asking(bool),
    /// Mining on or off, while the node runs.
    Mining(bool),
    /// Mining pays the public balance (`true`) or the private one.
    Rewards(bool),
    /// How many threads mine.
    Threads(u16),
    /// Fast mode on or off.
    Fast(bool),
    /// The minutes the wallet stays open idle.
    IdleFor(u64),
    /// Dark mode on, or off for the light theme.
    Dark(bool),
    /// The dialog that changes the private card (0) or the public one, opened, or closed.
    Card(Option<usize>),
    /// The colour chosen for the card whose dialog is open.
    Colour(usize),
    /// The style chosen for the card whose dialog is open.
    Styled(usize),
    /// Help's topic.
    Topic(usize),
    /// Show the passphrase as typed, or hide it again.
    Reveal,
    /// The dialog that turns the relay on (`true`) or off, opened, or closed.
    RelayAsk(Option<relay::Ask>),
    /// The box that says this computer's address is shown to everyone, ticked or not.
    RelayAgreed(bool),
    /// Whether the parts of what the relay holds show.
    RelayDetails(bool),
    /// This computer's node's name, what the chain has of its relay, and the wallet's bonds.
    Relayed(Option<String>, Option<wallet::Relayed>, Vec<wallet::Bond>),
    /// Check again whether others reach this computer.
    RelayReach,
    /// Whether others reach this computer, and at which place; the wallet's error code if no node could say.
    Reached(Result<(String, bool), String>),
    /// Yes in a relay's dialog.
    RelayGo,
    /// An address of this wallet's free to own a relay's bond.
    Owner(String),
    /// Why a relay's dialog could not go on.
    RelayFailed(String),
    /// A bond posted or ended, as asked; or why not.
    RelayDone(relay::Ask, Result<(), String>),
    /// The calls the wallet program answers.
    Calls(Vec<String>),
    /// A step in answering what a site asks.
    Site(site::Step),
    /// A step of cancelling a payment.
    Cancel(cancel::Step),
    /// A step on the page of tokens and NFTs.
    Items(items::Step),
    /// A step on the page of private contracts.
    Rules(rules::Step),
    /// The passphrase forgotten: on to the 24 words, which seal under a new one.
    Forgot,
    /// The dialog that changes the passphrase, opened or closed.
    Changing(bool),
    /// Whether the passphrase was changed, or why not.
    Changed(Result<(), String>),
    /// The next address not given out yet, asked for.
    NewAddress,
    /// A payment request's text for the amount and memo typed, or why there is none.
    Requested((String, String, bool), Result<String, Refusal>),
    /// A suggested word pressed, for the Restore box it was offered for.
    Suggested(usize, &'static str),
    /// Open the app's folder.
    Folder,
    /// The folder's size in bytes.
    Sized(u64),
    /// Start the node.
    Start,
    /// The node is ready to start: its mining address written where it mines.
    Ready(Result<(), String>),
    /// Stop the node.
    Stop,
    /// The node told to stop has ended.
    Ended,
    /// The window's close button.
    Close(iced::window::Id),
    /// What was asked from outside the window (the icon, a second start), or `None` once nothing can ask.
    Tray(Option<tray::Asked>),
    /// Read the node's log again.
    Watch,
    /// Send the refused payment to the node directly.
    Direct,
    /// See whether the wallet has sat idle long enough to lock.
    Idle,
    /// The fields have stayed this payment a moment: ask the wallet its fee.
    Price(Payment),
    /// The wallet's fee for a payment, or its refusal.
    Priced(Payment, Result<u64, String>),
}

/// The app's state.
#[expect(clippy::struct_excessive_bools, reason = "each is one switch of the screen, independent of the others")]
struct App {
    /// The folder everything is kept in.
    folder: PathBuf,
    /// What is on screen.
    screen: Screen,
    /// A new wallet (`true`) or a restore, as chosen on the first screen.
    new: bool,
    /// The new wallet's words, or the restored ones once counted.
    words: Secret,
    /// The birthday of `words` if they were made here, and none for words typed in: a wallet paid before the
    /// birthday it is given would not show those coins.
    born: Option<u64>,
    /// The fields on the screen, in order; a payment's passphrase the fourth, a restored wallet's words all 24.
    fields: Vec<Secret>,
    /// The wallet's service, while the app has one.
    service: Option<Arc<Service>>,
    /// What went wrong last, said under the screen.
    error: Option<String>,
    /// Why the payment on screen was refused.
    failure: Option<Refusal>,
    /// The balances, private and public, once read.
    balances: Option<(String, String)>,
    /// What of the public one can be spent now, in units (`wallet::Balances::public_ready`).
    public_ready: u64,
    /// The same of the private one (`wallet::Balances::private_ready`).
    private_ready: u64,
    /// The older notes that move before the next payment (protocol 15), and whether the wallet is moving them
    /// now, which it does when it is opened: no payment goes with a move.
    moves: (u64, bool),
    /// The mining rewards not yet spendable, in NLZ, and the first block one of them can be spent at.
    mining: Option<(String, u64)>,
    /// The coins too old to spend until the wallet moves them, in NLZ.
    older: Option<String>,
    /// While coins wait to move: what a payment can spend now, what is still moving, and the seconds until it has
    /// (`wallet::Balances::later`).
    later: Option<(String, String, u64)>,
    /// Whether the balances and Activity are from after the wallet read the chain since it was last opened: until
    /// then they are its last time's, and a payment just sent may be missing.
    fresh: (bool, bool),
    /// The private address and the public one, once read, and the public one as a QR code.
    addresses: Option<(String, String, Option<qr_code::Data>)>,
    /// The wallet's first public address, once read: where a move to the public balance pays, by which Activity knows
    /// it for one.
    own: Option<String>,
    /// The address Receive shows.
    asked: Asked,
    /// The payment last reviewed, and the seconds it has been proving.
    payment: (Payment, u64),
    /// The fee the payment last sent paid, as the wallet said.
    paid: Option<u64>,
    /// Whether a move is from the public balance into the private one.
    shielding: bool,
    /// Whether Send pays from the public coins, and whether the wallet does so when asked
    /// (`wallet::Balances::pays_public`).
    public_pay: (bool, bool),
    /// Whether amounts show.
    amounts: Amounts,
    /// When the person last did something.
    touched: std::time::Instant,
    /// The node this app started, whether Run a node mines, and what its log says.
    node: (Option<std::process::Child>, bool, node::Seen),
    /// The miner's rate, sample by sample, while the node runs and mines: begun afresh whenever it starts or stops.
    rates: node::Rates,
    /// What follows once the node, told to stop, has ended: it saves its chain first, on a thread of its own.
    stopping: Option<After>,
    /// How many threads are ending what the app started: it exits once all have, so none of it outlives the app.
    ending: usize,
    /// Whether the node ended by itself, until one is started again.
    died: bool,
    /// The port the node was given and the one it listens on, when that one was taken.
    moved: Option<(u16, u16)>,
    /// Activity's lines once read, which of them show, and the one opened.
    activity: (Vec<wallet::Entry>, Shown, Option<usize>),
    /// The public payments that relays have signed and no block holds yet: those arriving are shown above Activity's
    /// lines, and the wallet's own are among them.
    arriving: Vec<wallet::Entry>,
    /// The step the payment being sent is at (`wallet::Event::Step`).
    at: usize,
    /// The payment just sent, by its ID, and what the relays last said of it.
    sent: (String, Option<wallet::Relays>),
    /// The payment last sent, as Activity's lines, and the height it was sent at, until the wallet lists it.
    just: Option<(Vec<wallet::Entry>, u64)>,
    /// The people Send pays beside the one in its fields.
    people: Vec<wallet::Payee>,
    /// The screen the payment on screen was made on: Send or Move.
    from: Screen,
    /// The payment the wallet was last asked the fee of, and its answer once given.
    priced: Option<(Payment, Option<Result<u64, String>>)>,
    /// The fee All left room for, while the amount is still all of the balance.
    all: Option<u64>,
    /// How the wallet stands with the chain.
    chain: Chain,
    /// Whether the network runs newer rules than this app: it needs an update.
    old: bool,
    /// The first-run screen, or Locked, whose wallet program is at work: its button waits for it.
    busy: Option<Screen>,
    /// On Locked: whether the passphrase typed is kept once it opens the wallet; and whether the one Open is
    /// trying is the kept one.
    #[cfg(feature = "public-test-network")]
    remember: (bool, bool),
    /// The icon in the notification area, where closing the window leaves the app, and a second start's call.
    tray: Option<tray::Tray>,
    /// Whether the dialog that asks what the node should do is open.
    asking: bool,
    /// The choices the folder keeps.
    kept: settings::Kept,
    /// How the app looks, as the folder keeps it.
    look: look::Look,
    /// The card whose dialog is open.
    editing: Option<usize>,
    /// Whether a message to read the node's log again is on its way.
    watched: bool,
    /// Help's topic.
    topic: usize,
    /// The screen Help was opened over before the wallet was open, to go back to.
    before: Option<Screen>,
    /// Whether the passphrase shows as typed.
    revealed: bool,
    /// The Restore box last typed in, whose word is suggested.
    typing: usize,
    /// The box of the check whose word did not match, until something is typed.
    missed: Option<usize>,
    /// The calls the wallet program answers: what needs one it lacks is not shown.
    calls: Vec<String>,
    /// When the wallet was last told that a person is at the app.
    told: std::time::Instant,
    /// The service last asked to read from this computer's node, and the node's port: asked once for each.
    turned: Option<(u64, u16)>,
    /// Whether Restore was reached from the locked screen, for a passphrase forgotten.
    forgot: bool,
    /// Whether the dialog that changes the passphrase is open, and whether it was just changed.
    changing: (bool, bool),
    /// The payment request Receive shows for the amount typed, and its code where it fits one.
    request: Option<(String, Option<qr_code::Data>)>,
    /// The folder's size in bytes, once counted.
    size: Option<u64>,
    /// This computer as a relay.
    relay: relay::Relay,
    /// Whether the dialog that sets the wallet aside for another is open, and whether that is under way.
    another: (bool, bool),
    /// The wallets set aside here, newest first, each with the seconds since 1970 it was set aside at.
    asides: Vec<(String, u64)>,
    /// What a site asks, while it is on screen.
    site: Option<site::Asking>,
    /// The payment the person is asked whether to cancel.
    cancel: Option<cancel::Asking>,
    /// The page of tokens and NFTs: its lists, the one opened, and its dialog.
    items: items::Items,
    /// The page of private contracts: its list, the one opened, and its form.
    rules: rules::Rules,
}

impl App {
    /// The app on `folder`: the first run if the folder has no words, else locked.
    fn at(folder: PathBuf) -> Self {
        let first = std::fs::metadata(folder.join("words")).map_or(true, |file| file.len() == 0);
        Self {
            asking: false,
            kept: settings::Kept::read(&folder),
            look: look::Look::read(&folder),
            editing: None,
            watched: false,
            topic: 0,
            before: None,
            revealed: false,
            typing: 0,
            missed: None,
            forgot: false,
            changing: (false, false),
            request: None,
            calls: Vec::new(),
            told: std::time::Instant::now(),
            turned: None,
            size: None,
            relay: relay::Relay::default(),
            another: (false, false),
            asides: Vec::new(),
            site: None,
            cancel: None,
            items: items::Items::default(),
            rules: rules::Rules::default(),
            folder,
            screen: if first { Screen::Setup } else { Screen::Locked },
            new: true,
            words: Secret::default(),
            born: None,
            fields: vec![Secret::default(); FIELDS],
            people: Vec::new(),
            service: None,
            error: None,
            failure: None,
            balances: None,
            public_ready: 0,
            private_ready: 0,
            moves: (0, false),
            mining: None,
            older: None,
            later: None,
            fresh: (false, false),
            addresses: None,
            own: None,
            payment: (Payment::default(), 0),
            paid: None,
            priced: None,
            all: None,
            asked: Asked::Private { full: false },
            shielding: true,
            public_pay: (false, false),
            amounts: Amounts::Shown,
            from: Screen::Send,
            activity: (Vec::new(), Shown::All, None),
            arriving: Vec::new(),
            at: 0,
            sent: (String::new(), None),
            just: None,
            node: (None, true, node::Seen::default()),
            rates: node::Rates::default(),
            stopping: None,
            ending: 0,
            died: false,
            moved: None,
            touched: std::time::Instant::now(),
            chain: Chain::Reading(None, None),
            old: false,
            busy: None,
            #[cfg(feature = "public-test-network")]
            remember: (false, false),
            tray: None,
        }
    }

    /// The app as it starts in its window, with `tray`, heard from then on.
    fn boot(folder: PathBuf, tray: Option<tray::Tray>) -> (Self, Task<Message>) {
        let mut app = Self::at(folder);
        app.tray = tray;
        style::set(!app.look.dark);
        let asks = app.tray_asks();
        // The node mines while the wallet is still locked.
        let resumed = app.resume();
        let kept = app.open_kept();
        // A locked wallet has no service yet: one is started for the question of what its program can do.
        let folder = app.folder.clone();
        let calls = if app.screen == Screen::Locked {
            Task::perform(off(move || wallet::calls_at(&folder)), Message::Calls)
        } else {
            // And where no wallet is, it says which were set aside.
            Task::perform(off(move || aside::asides_at(&folder)), Message::Asides)
        };
        (app, Task::batch([asks, calls, resumed, kept]))
    }

    /// What the passphrase this computer keeps makes of an answer or a switch, in a build for the public test
    /// network; `None` for a message it leaves to `step`.
    #[cfg(feature = "public-test-network")]
    fn remembered(&mut self, message: &Message) -> Option<Task<Message>> {
        match message {
            Message::Opened(Ok(service)) if self.remember != (false, false) && self.stopping != Some(After::Quit) => {
                // Kept only once it has opened the wallet; a file that cannot be written leaves the setting off.
                if std::mem::take(&mut self.remember).0 && remember::keep(&self.folder, &self.fields[0]).is_err() {
                    let _ = remember::forget(&self.folder);
                }
                Some(self.opened_with(Arc::clone(service)))
            }
            // The kept passphrase no longer opens the wallet, changed elsewhere: forgotten, and asked for as ever. Any
            // other failure, a wallet program that did not start or a node that did not answer, keeps it and is said.
            Message::Opened(Err(error)) if self.remember.1 => {
                self.remember.1 = false;
                if error != word("locked.wrong") {
                    return None;
                }
                let _ = remember::forget(&self.folder);
                self.clear();
                Some(Task::none())
            }
            Message::Remember(on) if self.screen == Screen::Locked => {
                self.remember.0 = *on;
                Some(Task::none())
            }
            Message::Remember(_) => {
                self.error = remember::forget(&self.folder).err().map(|e| e.to_string());
                Some(Task::none())
            }
            _ => None,
        }
    }

    /// The wallet opened at start with the passphrase this computer keeps, in a build for the public test network;
    /// nothing in any other build.
    #[cfg_attr(not(feature = "public-test-network"), allow(clippy::unused_self))]
    fn open_kept(&mut self) -> Task<Message> {
        #[cfg(feature = "public-test-network")]
        if self.screen == Screen::Locked
            && let Some(kept) = remember::read(&self.folder)
        {
            (self.fields[0], self.remember) = (kept, (false, true));
            return self.next();
        }
        Task::none()
    }

    /// A message with the next thing asked of the icon in the notification area.
    fn tray_asks(&self) -> Task<Message> {
        self.tray.as_ref().map_or_else(Task::none, |tray| Task::perform(off(tray.heard()), Message::Tray))
    }

    /// What was asked of the app from outside its window.
    fn called(&mut self, asked: tray::Asked) -> Task<Message> {
        let link = match asked {
            tray::Asked::Quit => return self.quit(),
            tray::Asked::Open => Task::none(),
            tray::Asked::Link(link) => self.linked(link),
        };
        Task::batch([Self::show(), link, self.tray_asks()])
    }

    /// Closing hides the window in the notification area, the node still running and the wallet locking as it
    /// would; with no such area it ends the app.
    fn close(&mut self, window: iced::window::Id) -> Task<Message> {
        if self.tray.as_ref().is_some_and(|tray| tray.hides) {
            iced::window::set_mode(window, iced::window::Mode::Hidden)
        } else {
            self.quit()
        }
    }

    /// The window shown again and brought forward, out of the taskbar first: a minimized one takes no focus.
    fn show() -> Task<Message> {
        iced::window::latest().and_then(|window| {
            Task::batch([
                iced::window::set_mode(window, iced::window::Mode::Windowed),
                iced::window::minimize(window, false),
                iced::window::gain_focus(window),
            ])
        })
    }

    /// Ends the wallet's service and the node, then the app: on a thread, the window saying so
    /// meanwhile, since a node may take long to save its chain.
    fn quit(&mut self) -> Task<Message> {
        self.stopping = Some(After::Quit);
        self.ending += 1;
        self.clear();
        self.words = Secret::default();
        let (service, node) = (self.service.take(), self.node.0.take());
        Task::perform(off(move || end(service, node)), |()| Message::Ended)
    }

    /// The node told to stop, if one runs, and what follows once it has.
    fn halt(&mut self, after: After) -> Task<Message> {
        self.rates = node::Rates::default();
        let Some(node) = self.node.0.take() else { return Task::none() };
        self.stopping = Some(after);
        self.ending += 1;
        Task::perform(off(move || end(None, Some(node))), |()| Message::Ended)
    }

    /// What one thread was ending has ended.
    fn ended(&mut self) -> Task<Message> {
        self.ending = self.ending.saturating_sub(1);
        if self.ending > 0 {
            return Task::none();
        }
        // The window says it is stopping until it closes.
        if self.stopping == Some(After::Quit) {
            return iced::exit();
        }
        match self.stopping.take() {
            Some(After::Again) => self.ready(),
            Some(After::Aside) => self.set_aside(),
            _ => Task::none(),
        }
    }

    /// Whether this computer runs a node, one that is stopping included.
    const fn runs(&self) -> bool {
        self.node.0.is_some() || self.stopping.is_some()
    }

    /// The wallet goes back to the network's nodes, and may turn to this computer's again if one runs again.
    fn turn_back(&mut self) {
        self.turned = None;
        let calls = self.can("use-node");
        if let Some(service) = self.service.clone().filter(|_| calls) {
            std::thread::spawn(move || wallet::leave_node(&service));
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // What a person does, not what a program answers, keeps the wallet open.
        let answer = matches!(
            message,
            Message::Tick
                | Message::Watch
                | Message::Ended
                | Message::Idle
                | Message::Price(_)
                | Message::Calls(_)
                | Message::Moved(..)
                | Message::Asides(_)
                | Message::Sized(_)
                | Message::Changed(_)
                | Message::Requested(..)
                | Message::Priced(..)
                | Message::Balance(_)
                | Message::Renewed
                | Message::MovedNow(_)
                | Message::Addresses(_)
                | Message::Own(_)
                | Message::Listed(..)
                | Message::Relayed(..)
                | Message::Reached(_)
                | Message::Owner(_)
                | Message::Refused(_)
                | Message::Event(..)
                | Message::Ready(_)
                | Message::Made(_)
                | Message::Done(_)
                | Message::Opened(_)
                | Message::Paid(..)
                | Message::Site(site::Step::Read(..) | site::Step::Answered(..))
                | Message::Cancel(cancel::Step::Answered(_))
                // A page's link comes this way too, and would keep a wallet nobody is at open.
                | Message::Tray(_)
        ) || matches!(&message, Message::Items(step) if step.answers())
            || matches!(&message, Message::Rules(step) if step.answers());
        if !answer {
            self.touched = std::time::Instant::now();
            self.touch();
        }
        let task = self.step(message);
        // A payment whose fields changed is priced once they rest half a second, so typing does not run the wallet
        // at each key.
        let payment = self.payment().filter(|_| self.forming());
        match payment {
            Some(payment) if self.priced.as_ref().is_none_or(|(priced, _)| *priced != payment) => {
                self.priced = Some((payment.clone(), None));
                let rest =
                    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_millis(500))), |()| ());
                Task::batch([task, rest.map(move |()| Message::Price(payment.clone()))])
            }
            _ => task,
        }
    }

    /// Whether `message` answers what was asked of the wallet before it locked: nobody is told, so no answer opens a
    /// screen past the lock or brings back what it wiped. So too for the 24 words, once the person has gone back, which
    /// wiped them, and for a refusal of what another screen asked.
    fn late(&self, message: &Message) -> bool {
        match message {
            Message::Done(_) => return self.screen != Screen::Restore || self.words.0.is_empty(),
            // Words made never take the place of words typed in since they were asked for.
            Message::Made(Ok(_)) => return self.screen != Screen::Setup || !self.new,
            Message::Made(Err(_)) | Message::Opened(Err(_)) => {
                return self.busy.is_some_and(|asked| asked != self.screen);
            }
            _ => {}
        }
        let answer = matches!(
            message,
            Message::Balance(_)
                | Message::Addresses(_)
                | Message::Own(_)
                | Message::Listed(..)
                | Message::Relayed(..)
                | Message::Reached(_)
                | Message::Owner(_)
                | Message::RelayFailed(_)
                | Message::RelayDone(..)
                | Message::Requested(..)
                | Message::Priced(..)
                | Message::MovedNow(_)
                | Message::Paid(..)
                | Message::Changed(_)
                | Message::Cancel(_)
                | Message::Items(_)
                | Message::Rules(_)
                | Message::Refused(_)
        );
        answer && !self.opened_now()
    }

    /// What a message does.
    fn step(&mut self, message: Message) -> Task<Message> {
        let late = self.late(&message);
        if !late && !quiet(&message) {
            self.error = None;
        }
        if matches!(message, Message::Made(_) | Message::Done(_) | Message::Opened(_) | Message::Changed(_)) {
            self.busy = None;
        }
        match &message {
            Message::RelayDone(ask, done) => return self.relay_done(ask, done.clone(), late),
            _ if late => return Task::none(),
            _ => {}
        }
        if let Some(task) = self.chosen(&message) {
            return task;
        }
        match message {
            Message::Chosen(new) => self.new = new,
            Message::Next if self.busy.is_some() => {}
            Message::Next => return self.next(),
            Message::Back if self.before.is_some() => self.screen = self.before.take().unwrap_or(Screen::Setup),
            Message::Back => self.back(),
            Message::Made(Ok((words, born))) => {
                (self.words, self.born) = (words, born);
                self.screen = Screen::Words;
            }
            Message::Typed(at, typed) => return self.typed(at, typed),
            // The words are right: on to the passphrase.
            Message::Done(Ok(())) => {
                self.clear();
                self.screen = Screen::Passphrase;
            }
            // Quit came while the wallet was opening: it ends too, and nothing is paid or started.
            Message::Opened(Ok(service)) if self.stopping == Some(After::Quit) => {
                self.service = Some(service);
                return self.quit();
            }
            Message::Opened(Ok(service)) => return self.opened_with(service),
            Message::Go(screen) => return self.go(screen),
            Message::Balance(balances) => self.balance(balances),
            Message::Renewed => return self.balance_again(),
            Message::MoveNow => return self.move_now(),
            Message::MovedNow(moved) => return self.moved_now(moved),
            Message::Own(public) => self.own = Some(public),
            Message::Addresses((private, public)) => {
                let code = qr_code::Data::new(&public).ok();
                self.addresses = Some((private, public, code));
            }
            Message::Copy(copied) => return clipboard::write(copied),
            Message::Paste => return clipboard::read().map(|read| Message::Typed(0, Secret(read.unwrap_or_default()))),
            Message::All => self.all(self.most(), true),
            Message::Tick if self.screen == Screen::Sending => {
                self.payment.1 += 1;
                return second();
            }
            Message::Price(payment) => return self.price(payment),
            Message::Priced(payment, fee) => self.priced(&payment, fee),
            // Only the payment on screen: one the wallet locked on is wiped, and shows in Activity once it is open again.
            Message::Paid(payment, said) if payment == self.payment.0 => self.paid(said),
            Message::Change => self.change(),
            Message::Direction(shielding) => self.shielding = shielding,
            Message::From(public) => self.public_pay.0 = public,
            Message::Ask(asked) => {
                self.asked = asked;
                return self.request();
            }
            Message::Listed(entries, fresh) => {
                self.fresh.1 |= fresh;
                self.list(entries);
            }
            Message::Show(shown) => self.activity = (std::mem::take(&mut self.activity.0), shown, None),
            Message::Pick(at) => self.activity.2 = Some(at),
            Message::Direct if self.screen == Screen::Failed => return self.pay(true),
            Message::Ready(Ok(())) if !self.runs() => return self.begin(),
            Message::Ended => return self.ended(),
            Message::Close(window) => return self.close(window),
            Message::Tray(Some(asked)) => return self.called(asked),
            Message::Site(step) => return self.site_step(step),
            Message::Cancel(step) => return self.cancel_step(step),
            Message::Items(step) => return self.items_step(step),
            Message::Rules(step) => return self.rules_step(step),
            Message::Watch if self.node.0.is_some() => {
                self.watch_node();
                return watch();
            }
            Message::Watch => self.watched = false,
            // A payment on its way is not interrupted; the wallet locks once it is done and idle again.
            Message::Idle if self.screen == Screen::Sending => return idle(),
            Message::Idle if self.opened_now() && self.idle() => return self.step(Message::Lock),
            Message::Idle if self.opened_now() => return idle(),
            Message::Event(run, event) if self.service.as_ref().is_some_and(|service| service.run == run) => {
                return self.told(event);
            }
            Message::Lock => return self.lock(),
            Message::Hide => self.amounts = self.amounts.other(),
            // The chain is not read yet: the service tells when it is, and the screen reads again.
            Message::Refused(refusal) if refusal.code == "unread" => {}
            Message::Refused(refusal) if refusal.code == "locked" => return self.step(Message::Lock),
            Message::Refused(refusal) => self.error = Some(refusal.message),
            Message::Made(Err(error))
            | Message::Done(Err(error))
            | Message::Opened(Err(error))
            | Message::Ready(Err(error)) => self.failed(error),
            // The rest is for no screen now on: a tick with no payment proving, an answer come too late.
            _ => {}
        }
        Task::none()
    }

    /// What went wrong, said on the screen. A passphrase that did not open the wallet is not left in its field.
    fn failed(&mut self, error: String) {
        if self.screen == Screen::Locked {
            self.clear();
        }
        self.error = Some(error);
    }

    /// The node started, once the folder is ready for it, and watched.
    fn begin(&mut self) -> Task<Message> {
        match node::start(&self.folder, self.node.1) {
            Ok((child, port)) => {
                (self.node.0, self.died, self.rates) = (Some(child), false, node::Rates::default());
                let asked = node::port(&self.folder);
                self.moved = (port != asked).then_some((asked, port));
                // One reading of the log at a time, however often the node is started again.
                if std::mem::replace(&mut self.watched, true) { Task::none() } else { watch() }
            }
            Err(error) => {
                self.error = Some(error);
                Task::none()
            }
        }
    }

    /// A choice made on Run a node, Mining, Settings or Help, or a passphrase shown, and what follows from it;
    /// `None` for any other message.
    fn chosen(&mut self, message: &Message) -> Option<Task<Message>> {
        if let Some(task) = self.relay_step(message) {
            return Some(task);
        }
        #[cfg(feature = "public-test-network")]
        if let Some(task) = self.remembered(message) {
            return Some(task);
        }
        if self.looks(message) || self.people_step(message) {
            return Some(Task::none());
        }
        if let Some(task) = self.aside_step(message) {
            return Some(task);
        }
        match *message {
            Message::Mine(mine) => self.node.1 = mine,
            Message::Start => {
                self.asking = false;
                return Some(self.ready());
            }
            Message::Stop => {
                self.error = node::off(&self.folder).err();
                self.turn_back();
                // Mining is a screen of a node that runs.
                if self.screen == Screen::Mining {
                    self.screen = Screen::Node;
                }
                return Some(self.halt(After::Off));
            }
            Message::Asking(asking) => self.asking = asking,
            Message::Download => download(),
            Message::Mining(mine) => {
                self.node.1 = mine;
                return Some(self.again());
            }
            Message::Rewards(public) => {
                self.kept.public = public;
                return Some(self.again());
            }
            Message::Threads(threads) => {
                self.kept.threads = threads;
                return Some(self.keep());
            }
            Message::Fast(fast) => {
                self.kept.fast = fast;
                return Some(self.keep());
            }
            Message::IdleFor(idle) => {
                self.kept.idle = idle;
                self.error = self.kept.write(&self.folder).err();
            }
            Message::Topic(topic) => self.topic = topic,
            Message::Reveal => self.revealed = !self.revealed,
            Message::Calls(ref calls) => self.calls(calls),
            Message::Forgot => {
                (self.screen, self.new, self.forgot) = (Screen::Restore, false, true);
                self.clear();
            }
            Message::Changing(open) => {
                self.changing = (open, false);
                self.clear();
            }
            Message::Changed(ref changed) => match changed {
                Ok(()) => {
                    self.changing = (false, true);
                    self.clear();
                }
                Err(error) => self.error = Some(error.clone()),
            },
            Message::NewAddress => {
                let service = self.service.clone()?;
                self.request = None;
                self.clear();
                return Some(Task::perform(off(move || wallet::new_address(&service)), |given| match given {
                    Ok(given) => Message::Addresses(given),
                    // Every address the wallet watches is given out: said in the app's words.
                    Err(Refusal { code, message }) => Message::Refused(Refusal {
                        message: if code == "addresses" { word("receive.new.none").to_owned() } else { message },
                        code,
                    }),
                }));
            }
            Message::Requested(ref asked, ref made) => {
                // An answer for what is no longer typed is dropped.
                if *asked == self.asking_for() {
                    self.request = made.as_ref().ok().map(|text| (text.clone(), qr_code::Data::new(text).ok()));
                    self.error = made.as_ref().err().map(|refusal| refusal.message.clone());
                }
            }
            // Not typed and not pasted: the clipboard is left as it is.
            Message::Suggested(at, word) => {
                if let Some(field) = self.fields.get_mut(at) {
                    *field = Secret(word.to_owned());
                }
                self.typing = (at + 1).min(FIELDS - 1);
                return Some(Self::focus(at + 1));
            }
            Message::Folder => self.error = settings::open(&self.folder).err(),
            Message::Sized(size) => self.size = Some(size),
            _ => return None,
        }
        Some(Task::none())
    }

    /// The node started again with the choices as they now are, if one runs: it reads them only as it starts.
    fn again(&mut self) -> Task<Message> {
        if self.node.0.is_some() {
            self.node.2 = node::Seen::default();
        }
        self.halt(After::Again)
    }

    /// The choices written to the folder, and a node that mines started again with them.
    fn keep(&mut self) -> Task<Message> {
        match self.kept.write(&self.folder) {
            Ok(()) if self.node.1 => self.again(),
            Ok(()) => Task::none(),
            Err(error) => {
                self.error = Some(error);
                Task::none()
            }
        }
    }

    /// Whether the wallet has sat idle for as long as Settings lets it.
    fn idle(&self) -> bool {
        self.touched.elapsed() >= std::time::Duration::from_mins(self.kept.idle)
    }

    /// Takes note of the calls the wallet program answers; with those a site's link needs, this copy takes the links.
    fn calls(&mut self, calls: &[String]) {
        self.calls = calls.to_vec();
        if self.can("login") {
            site::register(&self.folder);
        }
    }

    /// Whether the wallet program answers `call`.
    fn can(&self, call: &str) -> bool {
        self.calls.iter().any(|known| known == call)
    }

    /// Tells the wallet that a person is at the app, at most every ten seconds: it locks by itself after ten
    /// minutes without a word, and only this app sees a person at a screen that asks it nothing.
    fn touch(&mut self) {
        if !self.opened_now() || !self.can("touch") || self.told.elapsed() < std::time::Duration::from_secs(10) {
            return;
        }
        let Some(service) = self.service.clone() else { return };
        self.told = std::time::Instant::now();
        std::thread::spawn(move || service.ask("touch", &[]));
    }

    /// The port this computer's node took.
    fn port(&self) -> u16 {
        self.moved.map_or_else(|| node::port(&self.folder), |(_, port)| port)
    }

    /// What the node's log says now, and whether the node still runs: one that ended by itself is not shown as on.
    fn watch_node(&mut self) {
        self.node.2 = node::seen(&node::tail(&self.folder));
        if self.node.0.as_mut().is_some_and(|node| !matches!(node.try_wait(), Ok(None))) {
            (self.node.0, self.died, self.rates) = (None, true, node::Rates::default());
            self.turn_back();
            if self.screen == Screen::Mining {
                self.screen = Screen::Node;
            }
            return;
        }
        if self.node.1 {
            self.rates.read(&self.folder);
        }
        self.turn();
    }

    /// Has the wallet read from this computer's node once that has caught up with the chain the wallet reads.
    fn turn(&mut self) {
        let (Some(service), Chain::Read(height), Some(own)) = (&self.service, self.chain, self.node.2.height) else {
            return;
        };
        let (port, service) = (self.port(), Arc::clone(service));
        let asked = Some((service.run, port));
        // The log gives the height once a minute, so a node a block behind in it has caught up.
        if own + 1 < height || !self.can("use-node") || self.turned == asked || service.reads_own(port) {
            return;
        }
        self.turned = asked;
        std::thread::spawn(move || wallet::use_node(&service, port));
    }

    /// Locked: the balances, the payments and every field wiped here, and the service told to wipe what it keeps.
    fn lock(&mut self) -> Task<Message> {
        (self.before, self.asking, self.revealed, self.editing) = (None, false, false, None);
        (self.forgot, self.changing, self.request) = (false, (false, false), None);
        (self.relay.seen, self.relay.asking, self.relay.agreed) = (None, None, false);
        (self.balances, self.failure, self.mining, self.chain) = (None, None, None, Chain::Reading(None, None));
        (self.later, self.addresses, self.own, self.just) = (None, None, None, None);
        (self.payment, self.paid, self.priced) = ((Payment::default(), 0), None, None);
        (self.older, self.moves.0, self.fresh) = (None, 0, (false, false));
        (self.activity, self.arriving) = ((Vec::new(), Shown::All, None), Vec::new());
        (self.sent, self.site, self.cancel) = ((String::new(), None), None, None);
        (self.items, self.rules) = (items::Items::default(), rules::Rules::default());
        self.screen = Screen::Locked;
        self.clear();
        let Some(service) = self.service.clone() else { return Task::none() };
        Task::perform(off(move || service.ask("lock", &[])), |_| ()).discard()
    }

    /// The screen before this one of the first run, or the lock screen again from a passphrase forgotten.
    fn back(&mut self) {
        // Words typed for a passphrase forgotten are not kept behind the lock screen.
        if self.screen == Screen::Restore && self.forgot {
            self.words = Secret::default();
        }
        // Never back past words already shown: a new wallet's words are made once.
        self.screen = match self.screen {
            Screen::Restore if self.forgot => Screen::Locked,
            Screen::Check => Screen::Words,
            Screen::Passphrase if self.new => Screen::Words,
            Screen::Passphrase => Screen::Restore,
            _ => Screen::Setup,
        };
        self.clear();
    }

    /// A field's new text. Words pasted in were on the clipboard, where any program reads them: it is emptied at
    /// once.
    fn typed(&mut self, at: usize, typed: Secret) -> Task<Message> {
        // An amount typed by hand is no longer all of the balance.
        self.all = self.all.filter(|_| at != 1);
        self.missed = None;
        let before = self.fields.get(at).map_or(0, |field| field.0.chars().count());
        let pasted = self.screen == Screen::Restore && typed.0.chars().count() > before + 1;
        // Several words into one box, or a space after one, go on into the boxes after it.
        if self.screen == Screen::Restore && typed.0.contains(char::is_whitespace) {
            let (words, on) = (typed.0.split_whitespace(), typed.0.split_whitespace().count() == 1);
            for (field, word) in self.fields.iter_mut().skip(at).zip(words) {
                *field = Secret(word.to_lowercase());
            }
            // One word and its space: on to the box after it. Several: to the first box they left empty.
            let filled = at + typed.0.split_whitespace().count();
            self.typing = filled.min(FIELDS - 1);
            let next = if on || filled < FIELDS { Self::focus(filled) } else { Task::none() };
            return if pasted { Task::batch([clipboard::write(String::new()), next]) } else { next };
        }
        if let Some(field) = self.fields.get_mut(at) {
            *field = typed;
        }
        self.typing = at;
        // A passphrase typed again is no longer the wrong one.
        if at == 3 && self.forming() {
            self.failure = None;
        }
        if self.screen == Screen::Receive {
            return self.request();
        }
        if pasted { clipboard::write(String::new()) } else { Task::none() }
    }

    /// Asks the wallet the fee of `payment`, if the form still makes it.
    fn price(&self, payment: Payment) -> Task<Message> {
        if let Some(service) = self.service.clone()
            && self.forming()
            && self.priced.as_ref().is_some_and(|(priced, _)| *priced == payment)
        {
            let moving = self
                .later
                .as_ref()
                .map(|(ready, _, seconds)| said("send.error.moving", &[("ready", ready), ("wait", &soon(*seconds))]));
            return Task::perform(
                off(move || {
                    let fee = wallet::fee(&service, &payment.people(), payment.public);
                    // The form lets through only what the balance covers, but one transaction spends at most 16
                    // notes of one pool: a bare too little is that, and only the longer answer is a payment waiting.
                    let waiting = |refusal: Refusal| match (refusal.code.as_str(), refusal.message.as_str()) {
                        ("moving", _) => moving.unwrap_or(refusal.message),
                        (_, said) if said.starts_with("payee ") => {
                            let n = said[6..].split(':').next().unwrap_or_default();
                            crate::words::said("send.people.wrong", &[("n", n)])
                        }
                        (_, "too little") => word("send.error.funds").to_owned(),
                        (_, said) if said.starts_with("too little until") => word("send.error.waiting").to_owned(),
                        _ => refusal.message,
                    };
                    (payment, fee.map_err(waiting))
                }),
                |(payment, fee)| Message::Priced(payment, fee),
            );
        }
        Task::none()
    }

    /// Goes on from the screen shown, if what is typed there allows it.
    fn next(&mut self) -> Task<Message> {
        // Copies of what was typed, the words or the passphrase among them: wiped when they go.
        let typed: Vec<Secret> = self.fields.iter().map(|field| Secret(field.0.trim().to_lowercase())).collect();
        match self.screen {
            Screen::Setup if self.new => {
                self.busy = Some(self.screen);
                return Task::perform(off(wallet::made), Message::Made);
            }
            Screen::Setup => self.screen = Screen::Restore,
            Screen::Words => self.screen = Screen::Check,
            Screen::Check => {
                let words: Vec<&str> = self.words.0.split_whitespace().collect();
                let wrong = CHECKED.iter().zip(&typed).find(|(n, typed)| words.get(**n - 1) != Some(&typed.0.as_str()));
                match wrong {
                    Some((n, _)) => {
                        self.missed = CHECKED.iter().position(|checked| checked == n);
                        self.error = Some(said("first.check.wrong", &[("n", &n.to_string())]));
                    }
                    None => self.screen = Screen::Passphrase,
                }
            }
            Screen::Restore => return self.restoring(&typed),
            Screen::Passphrase => {
                if self.fields[0].0.chars().count() < LEAST {
                    self.error = Some(said("first.pass.short", &[("least", &LEAST.to_string())]));
                } else if !self.fields[0].0.is_ascii() {
                    // The wallet seals words under ASCII alone, so the passphrase can be typed again on any keyboard.
                    self.error = Some(word("first.pass.keyboard").to_owned());
                } else if self.fields[0] != self.fields[1] {
                    self.error = Some(word("first.pass.differ").to_owned());
                } else {
                    // The service seals the words, new or restored, under the passphrase, and opens the wallet.
                    self.busy = Some(self.screen);
                    let (folder, words, passphrase) = (self.folder.clone(), self.words.clone(), self.fields[0].clone());
                    // A passphrase forgotten: the folder is left as it is, and the service kept if there is one.
                    let kept = self.service.clone().filter(|_| self.forgot);
                    let (forgot, born) = (self.forgot, self.born);
                    return Task::perform(
                        off(move || {
                            if !forgot {
                                wallet::settle(&folder)?;
                            }
                            let service = match kept {
                                Some(kept) => kept,
                                None => Arc::new(Service::start(&folder, None)?),
                            };
                            let mut fields = vec![("words", wallet::Value::Text(&words.0)), pass(&passphrase)];
                            fields.extend(born.map(|height| ("birthday", wallet::Value::Number(height))));
                            service.ask("restore", &fields).map_err(|refusal| match refusal.code.as_str() {
                                "exists" if forgot => word("locked.forgot.other").to_owned(),
                                _ => refusal.message,
                            })?;
                            Ok(service)
                        }),
                        Message::Opened,
                    );
                }
            }
            Screen::Send | Screen::Move | Screen::Failed => return self.pay(false),
            Screen::Settings if self.changing.0 => return self.reseal(),
            Screen::Locked => {
                self.busy = Some(self.screen);
                // The service is kept while its node answers; else a new one follows the next node that does.
                let (folder, kept, passphrase) = (self.folder.clone(), self.service.clone(), self.fields[0].clone());
                // This computer's node is read first only where the wallet had turned to it: one still fetching the
                // chain is turned to once it has it (`turn`).
                let port = self.port();
                let turned = self.node.0.is_some() && kept.as_ref().is_some_and(|kept| kept.reads_own(port));
                let own = turned.then_some(port);
                return Task::perform(
                    off(move || {
                        let nodes = wallet::node_at(&folder, own);
                        let service = match kept.filter(|kept| nodes.as_ref() == Some(&kept.nodes())) {
                            Some(kept) => kept,
                            None => Arc::new(Service::start(&folder, own)?),
                        };
                        service.ask("unlock", &[pass(&passphrase)]).map_err(|refusal| match refusal.code.as_str() {
                            "passphrase" => word("locked.wrong").to_owned(),
                            _ => refusal.message,
                        })?;
                        Ok(service)
                    }),
                    Message::Opened,
                );
            }
            _ => {}
        }
        if self.error.is_none() {
            self.clear();
        }
        Task::none()
    }

    /// The 24 words checked, and kept for the passphrase that will seal them.
    fn restoring(&mut self, typed: &[Secret]) -> Task<Message> {
        // The first box that holds no word a wallet uses, an empty one too.
        if let Some(wrong) = typed.iter().position(|word| !known(&word.0)) {
            self.error = Some(said("first.restore.wrong", &[("n", &(wrong + 1).to_string())]));
            return Task::none();
        }
        let words = Secret(typed.iter().map(|word| word.0.as_str()).collect::<Vec<_>>().join(" "));
        (self.words, self.born) = (words.clone(), None);
        self.busy = Some(self.screen);
        // A passphrase forgotten: another wallet's words are refused here, before a new passphrase is chosen
        // for them, where the wallet program can say so.
        let of = (self.forgot && self.can("words-match")).then(|| (self.folder.clone(), self.service.clone()));
        let check = move || {
            let made = wallet::run(&["address", "0"], Some(&words)).map(drop);
            made.map_err(|_| word("first.restore.no_wallet").to_owned())?;
            match of {
                Some((folder, kept)) if wallet::others(&folder, kept.as_deref(), &words) => {
                    Err(word("locked.forgot.other").to_owned())
                }
                _ => Ok(()),
            }
        };
        Task::perform(off(check), Message::Done)
    }

    /// Changes the passphrase to the one typed twice in the dialog, if the one typed first is the wallet's.
    fn reseal(&mut self) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        if self.fields[1].0.chars().count() < LEAST {
            self.error = Some(said("first.pass.short", &[("least", &LEAST.to_string())]));
        } else if !self.fields[1].0.is_ascii() {
            // The wallet seals words under ASCII alone, so the passphrase can be typed again on any keyboard.
            self.error = Some(word("first.pass.keyboard").to_owned());
        } else if self.fields[1] != self.fields[2] {
            self.error = Some(word("first.pass.differ").to_owned());
        } else {
            self.busy = Some(self.screen);
            let (passphrase, new) = (self.fields[0].clone(), self.fields[1].clone());
            #[cfg(feature = "public-test-network")]
            let folder = self.folder.clone();
            let change = move || {
                let changed = wallet::change(&service, &passphrase, &new);
                // A passphrase this computer keeps is the new one, or none: never the old one.
                #[cfg(feature = "public-test-network")]
                if changed.is_ok() && remember::on(&folder) && remember::keep(&folder, &new).is_err() {
                    let _ = remember::forget(&folder);
                }
                changed
            };
            return Task::perform(off(change), |changed| {
                Message::Changed(changed.map_err(|refusal| match refusal.code.as_str() {
                    "passphrase" => word("locked.wrong").to_owned(),
                    _ => refusal.message,
                }))
            });
        }
        Task::none()
    }

    /// What Receive asks for as typed: the amount, the memo, which a public address takes none of, and which
    /// address.
    fn asking_for(&self) -> (String, String, bool) {
        let open = self.asked == Asked::Public;
        let memo = if open { String::new() } else { self.fields[1].0.trim().to_owned() };
        (self.fields[0].0.trim().to_owned(), memo, open)
    }

    /// The payment request for what Receive asks for, made by the wallet; none while nothing is asked.
    fn request(&mut self) -> Task<Message> {
        let asked = self.asking_for();
        let amount = wallet::units(&asked.0).filter(|amount| *amount > 0);
        let (Some(service), Some((private, public, _))) = (self.service.clone(), &self.addresses) else {
            return Task::none();
        };
        if amount.is_none() && asked.1.is_empty() {
            self.request = None;
            return Task::none();
        }
        let address = if asked.2 { public.clone() } else { private.clone() };
        Task::perform(off(move || (wallet::request(&service, &address, amount, &asked.1), asked)), |(made, asked)| {
            Message::Requested(asked, made)
        })
    }

    fn balance(&mut self, balances: wallet::Balances) {
        let wallet::Balances {
            private,
            private_ready,
            public,
            public_ready,
            moves,
            mining,
            older,
            later,
            pays_public,
            reading,
        } = balances;
        (self.balances, self.moves.0, self.mining, self.older) = (Some((private, public)), moves, mining, older);
        (self.later, self.public_pay.1, self.public_ready, self.private_ready) =
            (later, pays_public, public_ready, private_ready);
        self.fresh.0 |= !reading;
    }

    /// Moves every older coin at once with the passphrase typed on Move, at the cost its button names.
    fn move_now(&mut self) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        let passphrase = std::mem::take(&mut self.fields[3]);
        self.moves.1 = true;
        Task::perform(off(move || wallet::move_now(&service, &passphrase)), Message::MovedNow)
    }

    /// Move now's answer: the balances read anew, and why it was refused if it was.
    fn moved_now(&mut self, moved: Result<(), Refusal>) -> Task<Message> {
        self.error = moved.err().map(|refusal| refusal.message);
        self.balance_again()
    }

    /// Move now, while some coins wait to move, once the passphrase is typed: not while the wallet moves them.
    fn move_now_button(&self) -> Option<Element<'_, Message>> {
        let typed = !self.fields[3].0.is_empty();
        let button = button(text(word("move.now")).size(13)).style(style::plain).padding([8, 14]).width(Length::Fill);
        self.later
            .as_ref()
            .filter(|_| !self.moves.1)
            .map(|_| button.on_press_maybe(typed.then_some(Message::MoveNow)).into())
    }

    /// The older coins are moved: payments go again, and the balances are read anew.
    fn balance_again(&mut self) -> Task<Message> {
        self.moves.1 = false;
        self.reads(self.screen)
    }

    /// The wallet open in `service`: Home, and the service's events listened to if it is a new one.
    fn opened_with(&mut self, service: Arc<Service>) -> Task<Message> {
        // The passphrase just typed moves the coins of older pools, which nothing else can spend.
        let (moved, passphrase) = (Arc::clone(&service), std::mem::take(&mut self.fields[0]));
        let renewed = Task::perform(off(move || wallet::renew(&moved, &passphrase)), |()| Message::Renewed);
        (self.moves.1, self.fresh) = (true, (false, false));
        self.clear();
        self.words = Secret::default();
        let new = self.service.as_ref().is_none_or(|kept| kept.run != service.run);
        let listened = if new { listen(&service) } else { Task::none() };
        let asked = Arc::clone(&service);
        let calls = Task::perform(off(move || wallet::calls(&asked)), Message::Calls);
        self.service = Some(service);
        let resumed = self.resume();
        Task::batch([self.go(Screen::Home), resumed, idle(), listened, renewed, calls])
    }

    /// A node that was running when the app last closed runs again. Before the wallet is opened it can only if
    /// nothing is to be asked of the wallet: the address it mines to is written already.
    fn resume(&mut self) -> Task<Message> {
        if self.runs() {
            return Task::none();
        }
        let run = std::fs::read_to_string(self.folder.join("run")).unwrap_or_default();
        self.node.1 = run.trim() != "node";
        let written = self.folder.join("address").exists() && self.kept.public == self.folder.join("rewards").exists();
        let asks = self.node.1 && !written;
        if !matches!(run.trim(), "node" | "miner") || (self.service.is_none() && asks) {
            return Task::none();
        }
        self.ready()
    }

    /// What an event of the service does: the screen read again once the chain is, Locked once the service locked
    /// or ended.
    fn told(&mut self, event: wallet::Event) -> Task<Message> {
        let service = self.service.clone();
        let again = || service.as_deref().map_or_else(Task::none, listen);
        match event {
            wallet::Event::Node(chain) => {
                self.chain = chain;
                // Read past the height the last payment was sent at, the wallet has it in its own list.
                self.just.take_if(|(_, sent)| matches!(chain, Chain::Read(height) if height > *sent));
                // What the wallet refused before this block it may allow now: the payment is priced again.
                self.priced = None;
                let read = matches!(chain, Chain::Read(_)) && self.opened_now();
                if !read {
                    return again();
                }
                // Home's balances and Activity too, whatever is on screen, until both are from after this reading.
                let home = !self.read() && self.screen != Screen::Home;
                let home = if home { self.reads(Screen::Home) } else { Task::none() };
                Task::batch([home, self.reads(self.screen), again()])
            }
            // The same list comes with each balance: only a new one changes the screen, and Activity with it.
            wallet::Event::Arriving(list) if self.opened_now() && list != self.arriving => {
                self.relist(|app| app.arriving = list);
                self.confirm();
                Task::batch([self.reads(self.screen), again()])
            }
            wallet::Event::Update(needed) => {
                self.old = needed;
                again()
            }
            wallet::Event::Step(at) => {
                self.at = at;
                again()
            }
            wallet::Event::Locked if self.opened_now() => Task::batch([self.step(Message::Lock), again()]),
            wallet::Event::Arriving(_) | wallet::Event::Locked => again(),
            wallet::Event::Ended => {
                self.service = None;
                // Ended while it paid, it gave no answer: the payment may have left.
                let ended = if self.screen == Screen::Sending { "error.ended.paying" } else { "error.ended" };
                let task = if self.opened_now() { self.step(Message::Lock) } else { Task::none() };
                self.error = Some(word(ended).to_owned());
                task
            }
        }
    }

    /// Makes the node ready to start: where it mines to, the wallet's first address, written if it is not there.
    fn ready(&self) -> Task<Message> {
        let (service, folder, mine, public) =
            (self.service.clone(), self.folder.clone(), self.node.1, self.kept.public);
        Task::perform(
            off(move || {
                let (address, rewards) = (folder.join("address"), folder.join("rewards"));
                // The wallet is asked its addresses only when a file is to be written.
                if mine && (!address.exists() || public != rewards.exists()) {
                    let service = service.ok_or_else(|| word("error.ended").to_owned())?;
                    let (private, open) = wallet::first(&service).map_err(|refusal| refusal.message)?;
                    std::fs::write(address, private).map_err(|e| e.to_string())?;
                    // The node pays `rewards` where there is one: the public address, or no such file.
                    let kept = if public { std::fs::write(rewards, open) } else { std::fs::remove_file(rewards) };
                    kept.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            }),
            Message::Ready,
        )
    }

    /// Shows `screen`, reading what it needs from the wallet.
    fn go(&mut self, screen: Screen) -> Task<Message> {
        if screen == Screen::Help {
            self.topic = help::topic(self.screen);
            // Before the wallet is open Help has no list of screens around it: Back returns from it.
            self.before = (!self.opened_now()).then_some(self.before.unwrap_or(self.screen));
        }
        (self.screen, self.failure) = (screen, None);
        self.rules.left();
        if matches!(screen, Screen::Send | Screen::Move | Screen::Receive) {
            self.clear();
        }
        (self.request, self.changing, self.activity.2) = (None, (false, false), None);
        if matches!(screen, Screen::Node | Screen::Mining) {
            self.node.2 = node::seen(&node::tail(&self.folder));
        }
        if screen == Screen::Settings {
            let folder = self.folder.clone();
            return Task::perform(off(move || settings::size(&folder)), Message::Sized);
        }
        self.reads(screen)
    }

    /// What `screen` reads from the service: the balances, the addresses or Activity.
    fn reads(&self, screen: Screen) -> Task<Message> {
        let Some(service) = self.service.clone() else { return Task::none() };
        let read = |task: fn(&Service) -> Result<Message, Refusal>| {
            let service = Arc::clone(&service);
            Task::perform(off(move || task(&service)), |read| read.unwrap_or_else(Message::Refused))
        };
        let balance = || read(|service| wallet::balances(service).map(Message::Balance));
        let newest = || read(|service| wallet::newest(service).map(Message::Addresses));
        let first = || read(|service| wallet::first(service).map(|(_, public)| Message::Own(public)));
        let activity = || {
            read(|service| {
                // Asked first: a list made after the wallet has read the chain has all of it.
                let fresh = !wallet::balances(service)?.reading;
                wallet::activity(service).map(|entries| Message::Listed(entries, fresh))
            })
        };
        match screen {
            Screen::Activity | Screen::Sent => activity(),
            Screen::Home => Task::batch([balance(), activity()]),
            Screen::Send => balance(),
            Screen::Items => self.items_read(),
            Screen::Rules => self.rules_read(),
            Screen::Receive => newest(),
            Screen::Move => Task::batch([balance(), first()]),
            Screen::Relay => Task::batch([balance(), self.relay_read(), self.reach()]),
            _ => Task::none(),
        }
    }

    /// Whether a payment's form is on screen: Send or Move.
    fn forming(&self) -> bool {
        matches!(self.screen, Screen::Send | Screen::Move)
    }

    /// The payment the form makes, if it can be sent: an address, an amount above nothing, and with the least fee
    /// no more than the balance it comes from. A move to the public balance pays the wallet's own public address.
    fn payment(&self) -> Option<Payment> {
        if self.screen == Screen::Send && !self.people.is_empty() {
            let covered = |payment: &Payment| {
                let due = payment.total().saturating_add(wallet::FEE);
                self.available().is_none_or(|have| due <= have)
            };
            return self.listed_payment().filter(covered);
        }
        let amount = wallet::units(&self.fields[1].0).filter(|amount| *amount > 0)?;
        let shield = self.screen == Screen::Move && self.shielding;
        let (to, memo) = match self.screen {
            Screen::Move if shield => (String::new(), String::new()),
            Screen::Move => (self.own.clone()?, String::new()),
            _ => (self.fields[0].0.trim().to_owned(), self.fields[2].0.clone()),
        };
        let public = shield || self.pays_publicly(&to);
        let fits = self.available().is_none_or(|have| amount.checked_add(wallet::FEE).is_some_and(|due| due <= have));
        ((shield || !to.is_empty()) && fits).then_some(Payment { to, amount, memo, public, others: Vec::new() })
    }

    /// Why the form makes no payment: the wallet, still busy, has not said where a move pays, a field is empty, or
    /// what is marked is wrong.
    fn missing(&self) -> Option<&'static str> {
        if self.screen == Screen::Move && !self.shielding && self.own.is_none() {
            Some("send.review.busy")
        } else if self.screen == Screen::Send && !self.people.is_empty() && wallet::public(&self.fields[0].0) {
            Some("send.people.private")
        } else if self.fields[1].0.is_empty() || self.screen == Screen::Send && self.fields[0].0.trim().is_empty() {
            // Nothing typed yet: the empty fields say it.
            None
        } else {
            Some("send.review.fix")
        }
    }

    /// The most fee the payment in the form can cost before the wallet names it: less when the public coins pay.
    fn most(&self) -> u64 {
        if self.spends_public() { wallet::PUBLIC_MOST } else { wallet::MOST }
    }

    /// Whether the form's payment spends the public coins: a move into the private balance, or Send from public.
    fn spends_public(&self) -> bool {
        (self.screen == Screen::Move && self.shielding) || self.pays_publicly(self.fields[0].0.trim())
    }

    /// Whether Send pays `to` from the public coins: asked for, a public address, and a wallet that does so.
    fn pays_publicly(&self, to: &str) -> bool {
        self.screen == Screen::Send && self.people.is_empty() && self.public_pay == (true, true) && wallet::public(to)
    }

    /// The fee the wallet said `payment` would pay, once it has.
    fn fee(&self, payment: &Payment) -> Option<u64> {
        match &self.priced {
            Some((priced, Some(Ok(fee)))) if priced == payment => Some(*fee),
            _ => None,
        }
    }

    /// The wallet's refusal of the payment in the fields, such as too little to pay it and its fee.
    fn refused(&self) -> Option<&str> {
        match (&self.priced, self.payment()) {
            (Some((priced, Some(Err(refused)))), Some(payment)) if *priced == payment => Some(refused),
            _ => None,
        }
    }

    /// The balance a payment comes from, in units, once read: the public one for a move into the private one, else
    /// the private one.
    /// All of the balance but `fee` as the amount; `again` says the wallet's own fee may still change it.
    fn all(&mut self, fee: u64, again: bool) {
        let all = self.available().map(|have| wallet::coins(have.saturating_sub(self.owed()).saturating_sub(fee)));
        self.fields[1] = Secret(all.unwrap_or_default());
        self.all = again.then_some(fee);
    }

    /// The wallet's fee for `payment`, kept if the form still makes it.
    fn priced(&mut self, payment: &Payment, fee: Result<u64, String>) {
        if let Some((priced, answer)) = &mut self.priced
            && priced == payment
        {
            *answer = Some(fee.clone());
            self.fit(fee.ok());
        }
    }

    /// All was worked out before the wallet named its fee. A lower fee raises the amount once; if that amount
    /// costs more, or is refused, the room for the highest fee comes back.
    fn fit(&mut self, fee: Option<u64>) {
        match (self.all, fee) {
            (Some(left), Some(fee)) if fee < left => self.all(fee, left == self.most()),
            (Some(left), fee) if fee != Some(left) => self.all(self.most(), false),
            _ => self.all = None,
        }
    }

    fn available(&self) -> Option<u64> {
        let (private, _) = self.balances.as_ref()?;
        if self.spends_public() {
            return Some(self.public_ready);
        }
        // A payment spends the ready coins: the rest is not offered until it has moved.
        wallet::units(self.later.as_ref().map_or(private, |(ready, ..)| ready))
    }

    /// Why the balance does not cover the amount typed: too little in it, or part of the public one in a payment
    /// not yet mined.
    fn short(&self) -> Option<String> {
        let typed = if self.listed_alone() { 0 } else { wallet::units(&self.fields[1].0)? };
        let due = typed.saturating_add(self.owed()).saturating_add(wallet::FEE);
        let have = self.available().filter(|have| due > *have)?;
        let public = self.balances.as_ref().and_then(|(_, public)| wallet::units(public)).unwrap_or(0);
        if self.spends_public() && due <= public {
            return Some(word("send.error.waiting").to_owned());
        }
        let nlz = |units: u64| format!("{} {}", wallet::coins(units), word("unit.nlz"));
        let (name, have) =
            if self.spends_public() { ("send.error.short.public", public) } else { ("send.error.short", have) };
        Some(said(name, &[("have", &nlz(have)), ("fee", &nlz(self.most()))]))
    }

    /// Whether the wallet is open: a screen past the first run and Locked.
    fn opened_now(&self) -> bool {
        self.before.is_none()
            && !matches!(
                self.screen,
                Screen::Setup | Screen::Words | Screen::Check | Screen::Restore | Screen::Passphrase | Screen::Locked
            )
    }

    /// Whether what is shown is from after the wallet read the chain since it was last opened.
    fn read(&self) -> bool {
        self.fresh == (true, true)
    }

    /// Whether a payment is on screen past its form.
    fn paying(&self) -> bool {
        matches!(self.screen, Screen::Sending | Screen::Sent | Screen::Failed)
    }

    /// The service's answer to a payment: sent, or refused, with why. A wrong passphrase is said on the review,
    /// the payment as it was.
    fn paid(&mut self, said: Result<String, Refusal>) {
        match said {
            Ok(id) => {
                (self.screen, self.sent) = (Screen::Sent, (id, None));
                self.confirm();
                let sent = if let Chain::Read(height) = self.chain { height } else { 0 };
                let payment = &self.payment.0;
                self.just = Some((payment.entries(self.from == Screen::Move), sent));
                let entries = std::mem::take(&mut self.activity.0);
                self.list(entries);
            }
            Err(refusal) if refusal.code == "passphrase" => {
                self.change();
                self.failure = Some(refusal);
            }
            Err(refusal) => (self.screen, self.failure) = (Screen::Failed, Some(refusal)),
        }
    }

    /// What the relays say of the payment just sent, kept once a block holds it and the wallet lists it no more.
    fn confirm(&mut self) {
        let sent = self.arriving.iter().find(|entry| !entry.came && entry.id == self.sent.0);
        self.sent.1 = sent.and_then(|sent| sent.relays).or(self.sent.1);
    }

    /// Activity's lines as the wallet lists them, under the payment just sent while they lack it: the wallet lists
    /// a payment from its next reading of the chain.
    fn list(&mut self, mut entries: Vec<wallet::Entry>) {
        let listed = |just: &wallet::Entry, sent: u64| {
            let same = |entry: &&wallet::Entry| {
                (entry.kind, entry.amount) == (just.kind, just.amount) && entry.cancel != Cancel::Done
            };
            entries.iter().filter(same).any(|entry| entry.block.is_none_or(|block| block >= sent))
        };
        self.just.take_if(|(just, sent)| just.iter().any(|just| listed(just, *sent)));
        // The relays' word goes with a payment that neither they nor the wallet list: its coins were spent otherwise.
        let known = |entry: &wallet::Entry| !entry.came && entry.id == self.sent.0 && entry.cancel != Cancel::Done;
        if !self.arriving.iter().chain(&entries).any(known) {
            self.sent.1 = None;
        }
        entries.splice(..0, self.just.iter().flat_map(|(just, _)| just.clone()));
        self.relist(|app| app.activity.0 = entries);
    }

    /// Changes Activity's lines; the one opened stays open where it then stands, so that no block that comes in takes
    /// a payment's card, and its button, from under a hand.
    fn relist(&mut self, change: impl FnOnce(&mut Self)) {
        let of = |entry: &wallet::Entry| (entry.id.clone(), entry.kind, entry.amount);
        let opened = self.activity.2.and_then(|at| self.lines().nth(at)).map(of);
        change(self);
        self.activity.2 = opened.and_then(|opened| self.lines().position(|entry| of(entry) == opened));
    }

    /// Back to the payment's form, filled as it was, to change it or send it again.
    fn change(&mut self) {
        let (payment, _) = &self.payment;
        let amount = if payment.amount > 0 { wallet::coins(payment.amount) } else { String::new() };
        let to = if self.from == Screen::Move { String::new() } else { payment.to.clone() };
        self.fields = vec![Secret(to), Secret(amount), Secret(payment.memo.clone()), Secret::default()];
        self.people = payment.others.clone();
        (self.screen, self.failure) = (self.from, None);
    }

    /// The passphrase field of a review, and under it the refusal of a wrong one.
    fn passphrase(&self) -> Element<'_, Message> {
        let wrong = self.failure.as_ref().is_some_and(|refusal| refusal.code == "passphrase");
        column![entry(word("send.passphrase"), 3, &self.fields[3], true)]
            .push(wrong.then(|| text(word("send.passphrase.wrong")).color(style::now().warn)))
            .spacing(8)
            .into()
    }

    /// Whether the payment on screen was refused for too few relays: sent on, it would reach the node tied to this
    /// computer's address.
    fn unrelayed(&self) -> bool {
        self.failure.as_ref().is_some_and(|refusal| refusal.code == "relays") && !self.untaken()
    }

    /// Whether relays were there and none took the payment on screen: tried again in a minute, it need not be sent
    /// from this computer's address.
    fn untaken(&self) -> bool {
        self.failure.as_ref().is_some_and(|refusal| refusal.message.starts_with("relays: no first relay"))
    }

    /// Send's choice of the balance a public payment comes from, the private one first.
    fn paid_from(&self) -> Element<'_, Message> {
        let way = |public: bool, name: &'static str| {
            button(text(word(name)))
                .style(style::seg(self.public_pay.0 == public))
                .padding([7, 18])
                .on_press(Message::From(public))
        };
        let ways = row![way(false, "balance.private"), way(true, "balance.public")];
        // Private stays the choice made for the person: while its notes are all in a payment not yet mined, it says
        // so before an amount is typed, the public one a tap away.
        let private = self.balances.as_ref().and_then(|(private, _)| wallet::units(private)).unwrap_or(0);
        let tied = !self.public_pay.0
            && self.private_ready <= wallet::FEE
            && private > self.private_ready
            && self.refused().is_none();
        column![cap("send.from"), container(ways).style(style::track).padding(3)]
            .push(tied.then(|| note(word("send.error.waiting"))))
            .spacing(8)
            .into()
    }

    /// Proves and sends the payment in the fields, or again the one refused; with `direct`, to the node itself, the
    /// person having agreed it may see this computer's address.
    fn pay(&mut self, direct: bool) -> Task<Message> {
        let payment = if self.screen == Screen::Failed { Some(self.payment.0.clone()) } else { self.payment() };
        let ready = self.screen == Screen::Failed || self.refused().is_none();
        let (Some(payment), Some(service)) = (payment.filter(|_| ready), self.service.clone()) else {
            return Task::none();
        };
        if self.fields[3].0.is_empty() {
            return Task::none();
        }
        // The passphrase goes to the service for this payment alone, and its field empties at once.
        let passphrase = std::mem::take(&mut self.fields[3]);
        if self.screen != Screen::Failed {
            (self.from, self.paid) = (self.screen, self.fee(&payment));
        }
        (self.payment, self.screen, self.failure) = ((payment.clone(), 0), Screen::Sending, None);
        self.at = 0;
        let asked = payment.clone();
        let paid = Task::perform(
            off(move || wallet::pay(&service, &passphrase, &payment.people(), payment.public, direct)),
            move |said| Message::Paid(asked.clone(), said),
        );
        Task::batch([paid, second()])
    }

    /// Empties the fields.
    fn clear(&mut self) {
        self.fields = vec![Secret::default(); FIELDS];
        self.people.clear();
        (self.public_pay.0, self.revealed, self.missed) = (false, false, None);
    }

    /// Whether the review's button sends: a payment the form makes, not refused, and the passphrase typed.
    fn sendable(&self, made: bool) -> bool {
        made && !self.moves.1 && self.refused().is_none() && !self.fields[3].0.is_empty()
    }

    /// The review's line when older notes hold a payment up: while the wallet moves them the button waits, and this
    /// says why. Else, when they move first (protocol 15), that they go just before the payment, and the time links
    /// them to it; a wallet that pays from public came after the one that stopped moving notes before a payment.
    fn moves_first(&self) -> Option<Element<'_, Message>> {
        let read = matches!(self.chain, Chain::Read(_));
        match (self.moves, &self.older) {
            ((_, true), _) if !read => Some(note(word("send.reading"))),
            ((_, true), Some(older)) => Some(note(&said("home.renewing", &[("amount", older)]))),
            ((_, true), None) => Some(note(word("send.renewing"))),
            _ if self.public_pay.1 => None,
            ((1, _), _) => Some(note(word("send.moves.one"))),
            ((moves, _), _) => (moves > 1).then(|| note(&said("send.moves", &[("n", &moves.to_string())]))),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        if self.stopping == Some(After::Quit) {
            let said = text(word("node.stopping")).size(17).color(style::now().head);
            return center(column![icon::mark(56.0), said].spacing(24).align_x(Alignment::Center)).into();
        }
        match self.screen {
            Screen::Home
            | Screen::Receive
            | Screen::Send
            | Screen::Move
            | Screen::Items
            | Screen::Rules
            | Screen::Activity
            | Screen::Node
            | Screen::Mining
            | Screen::Relay
            | Screen::Settings
            | Screen::Sending
            | Screen::Sent
            | Screen::Failed => self.opened(),
            Screen::Help if self.before.is_none() => self.opened(),
            Screen::Locked => self.locked(),
            _ => self.first(),
        }
    }

    /// The locked wallet: the mark, the passphrase and Open, in the middle of the window.
    fn locked(&self) -> Element<'_, Message> {
        let open = button(text(word("locked.open")).font(style::BOLD).width(Length::Fill).align_x(Alignment::Center))
            .style(style::act)
            .padding([14, 24])
            .width(Length::Fill)
            .on_press_maybe(self.busy.is_none().then_some(Message::Next));
        let page = column![
            icon::mark(56.0),
            text(word("locked.title")).size(24).font(style::BOLD).color(style::now().head),
            text(word("locked.lead")).color(style::now().muted),
        ]
        .push(container(self.secret("first.pass.one", 0, None)).padding(padding::top(12)))
        .push(self.error.clone().map(|error| text(error).color(style::now().warn)));
        #[cfg(feature = "public-test-network")]
        let page = page.push(self.remembers());
        let page = page
            .push(open)
            .push(self.can("restore").then(|| {
                button(text(word("locked.forgot")).size(13).color(style::now().muted))
                    .style(button::text)
                    .on_press(Message::Forgot)
            }))
            .spacing(16)
            .align_x(Alignment::Center)
            .max_width(408);
        let page = column![self.top(), container(page).center_x(Length::Fill).padding(padding::top(72))];
        let page = container(page.padding([24, 32])).width(Length::Fill).height(Length::Fill);
        match self.dialog() {
            Some(dialog) => stack![page, opaque(container(center(dialog)).style(style::veil).padding(16))].into(),
            None => page.into(),
        }
    }

    /// Locked's switch that keeps the passphrase for the next start, in a build for the public test network.
    #[cfg(feature = "public-test-network")]
    fn remembers(&self) -> Element<'_, Message> {
        let switch = iced::widget::toggler(self.remember.0).size(20).style(style::switch);
        row![text(word("locked.remember")).size(14).color(style::now().muted).width(Length::Fill)]
            .push(switch.on_toggle(Message::Remember))
            .align_y(Alignment::Center)
            .into()
    }

    /// The top of a screen before the wallet is open: the coin's mark, then Help and Quit.
    fn top(&self) -> Element<'_, Message> {
        let help =
            row![icon("help", 18.0, style::now().ink), text(word("first.help"))].spacing(8).align_y(Alignment::Center);
        let help = button(help).style(style::plain).padding([9, 18]).on_press(Message::Go(Screen::Help));
        let quit = button(text(word("first.quit")))
            .style(style::plain)
            .padding([9, 18])
            .on_press(Message::Tray(Some(tray::Asked::Quit)));
        // Help's Back is up here, where a long topic in a small window cannot push it out of sight.
        let back =
            row![icon("left", 18.0, style::now().ink), text(word("first.back"))].spacing(8).align_y(Alignment::Center);
        let back = button(back).style(style::plain).padding([9, 18]).on_press(Message::Back);
        row![mark(), space().width(Length::Fill)]
            .push((self.screen != Screen::Help).then_some(help))
            .push((self.screen == Screen::Help).then_some(back))
            .push(quit)
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
    }

    /// A passphrase's field under its label: hidden as typed until Show is pressed, with `end` at its right.
    fn secret<'a>(&'a self, label: &'static str, at: usize, end: Option<Element<'a, Message>>) -> Element<'a, Message> {
        let typed = text_input("", &self.fields[at].0)
            .secure(!self.revealed)
            .on_input(move |typed| Message::Typed(at, Secret(typed)))
            .on_submit(Message::Next)
            .style(style::bare)
            .padding([8, 0]);
        let show = button(text(word(if self.revealed { "first.pass.hide" } else { "first.pass.show" })).size(13))
            .style(style::plain)
            .padding([8, 14])
            .on_press(Message::Reveal);
        let end = end.unwrap_or_else(|| show.into());
        let field = container(row![typed, end].spacing(12).align_y(Alignment::Center))
            .style(style::block(style::now().field, 12.0))
            .padding(padding::left(14).right(6).top(4).bottom(4));
        column![cap(label), field].spacing(8).into()
    }

    /// A first-run screen: one question a page, under the coin's mark, its buttons at the foot.
    fn first(&self) -> Element<'_, Message> {
        let (title, lead, body, step): (&str, &str, Element<'_, Message>, usize) = match self.screen {
            Screen::Setup => {
                let body = column![
                    choice(self.new, true, "first.wallet.new", "first.wallet.new.text"),
                    choice(!self.new, false, "first.wallet.restore", "first.wallet.restore.text"),
                    self.set_aside_before(),
                ];
                (word("first.wallet.title"), word("first.wallet.lead"), body.spacing(12).into(), 1)
            }
            Screen::Words => (word("first.words.title"), word("first.words.lead"), self.words_shown(), 1),
            Screen::Check => (word("first.check.title"), word("first.check.lead"), self.words_checked(), 1),
            Screen::Restore => (word("first.restore.title"), word("first.restore.lead"), self.words_typed(), 1),
            Screen::Help => (word("nav.help"), "", scrollable(self.help(false)).height(Length::Fill).into(), 0),
            _ => (word("first.pass.title"), word("first.pass.lead"), self.passphrase_chosen(), 2),
        };
        let go = match self.screen {
            Screen::Setup => "first.continue",
            Screen::Words => "first.words.done",
            Screen::Check => "first.check.go",
            Screen::Restore => "first.restore.go",
            _ => "first.pass.go",
        };
        let back = (!matches!(self.screen, Screen::Setup | Screen::Help)).then(|| {
            button(
                row![icon("left", 18.0, style::now().ink), text(word("first.back"))]
                    .spacing(8)
                    .align_y(Alignment::Center),
            )
            .style(style::tall)
            .padding([14, 22])
            .on_press(Message::Back)
        });
        let ready = self.busy.is_none().then_some(Message::Next);
        let on = button(text(word(go)).font(style::BOLD)).style(style::act).padding([14, 24]).on_press_maybe(ready);
        let next = row![]
            .push(back)
            .push(space().width(Length::Fill))
            .push((self.screen != Screen::Help).then_some(on))
            .align_y(Alignment::Center);
        // Where the page is of the two: a bar a step, the one reached lit, and the count beside them.
        let bar = |lit: bool| {
            container(space()).width(28).height(3).style(style::fill(if lit {
                style::now().ink
            } else {
                style::now().edge2
            }))
        };
        let count = format!("{} {step} {} 2", word("first.step"), word("first.of")).to_uppercase();
        let count = text(count).font(style::MONO).size(11).color(style::now().dim);
        let steps = row![bar(true), bar(step > 1), space().width(4), count].spacing(6).align_y(Alignment::Center);
        let lead = container(text(lead).size(16).color(style::now().muted)).max_width(544);
        let error = self.error.clone().map(|error| {
            row![icon("x", 16.0, style::now().warn), text(error).size(13).color(style::now().warn)].spacing(8)
        });
        // Help's topic scrolls by itself. The other pages scroll where the window is too low for them, and keep the
        // error and the buttons at the foot whole.
        let body =
            if self.screen == Screen::Help { body } else { scrollable(body).spacing(10).height(Length::Fill).into() };
        let page = column![]
            .push((step > 0).then_some(steps))
            .push(text(title).size(32).font(style::BOLD).color(style::now().head))
            .push((self.screen != Screen::Help).then_some(lead))
            .push(body)
            .push(error)
            .push((self.screen != Screen::Help).then_some(next))
            .spacing(20)
            .max_width(if self.screen == Screen::Help { 920.0 } else { 656.0 });
        let page = column![self.top(), container(page).center_x(Length::Fill).height(Length::Fill)]
            .spacing(40)
            .padding(padding::top(24).left(32).right(32).bottom(40));
        container(page).width(Length::Fill).height(Length::Fill).into()
    }

    /// The 24 words as a grid of numbered boxes, four across, each drawn by `inside`.
    fn boxes<'a>(inside: impl Fn(usize) -> (Element<'a, Message>, iced::Color)) -> Element<'a, Message> {
        let rows = (0..6).map(|r| {
            let cells = (0..4).map(|c| {
                let at = r * 4 + c;
                let (shown, edge) = inside(at);
                let number = text(format!("{:>2}", at + 1)).font(style::MONO).size(11).color(style::now().dim);
                container(row![number, shown].spacing(10).align_y(Alignment::Center))
                    .style(style::boxed(edge))
                    .padding([0, 14])
                    .height(44)
                    .width(Length::Fill)
                    .align_y(Alignment::Center)
                    .into()
            });
            Row::with_children(cells).spacing(8).into()
        });
        Column::with_children(rows).spacing(8).into()
    }

    /// The cursor put in the grid's box `at`, if there is one.
    fn focus(at: usize) -> Task<Message> {
        if at < FIELDS { iced::widget::operation::focus(format!("word-{at}")) } else { Task::none() }
    }

    /// A box of the grid to type a word into: the field `at`.
    fn typed_box(&self, at: usize) -> Element<'_, Message> {
        text_input("", &self.fields[at].0)
            .id(format!("word-{at}"))
            .on_input(move |typed| Message::Typed(at, Secret(typed)))
            .on_submit(Message::Next)
            .style(style::bare)
            .font(style::MONO)
            .size(14)
            .padding(0)
            .into()
    }

    /// The new wallet's 24 words, and the warning.
    fn words_shown(&self) -> Element<'_, Message> {
        let words: Vec<&str> = self.words.0.split_whitespace().collect();
        let grid = Self::boxes(|at| {
            let word = words.get(at).copied().unwrap_or_default().to_owned();
            (text(word).font(style::MONO).size(14).into(), style::now().edge)
        });
        let warning = row![icon("lock", 16.0, style::now().dim), note(word("first.words.warning"))].spacing(10);
        column![grid, warning].spacing(20).into()
    }

    /// The grid with three of its words to type back, the rest hidden.
    fn words_checked(&self) -> Element<'_, Message> {
        Self::boxes(|at| match CHECKED.iter().position(|n| *n == at + 1) {
            Some(field) if self.missed == Some(field) => (self.typed_box(field), style::now().warn),
            Some(field) => (self.typed_box(field), style::now().quiet),
            None => (
                text("\u{b7}\u{b7}\u{b7}\u{b7}\u{b7}").font(style::MONO).size(14).color(style::now().dim).into(),
                style::now().edge,
            ),
        })
    }

    /// The grid to type a wallet's 24 words into: a box is red once no word a wallet uses starts as it does. Under
    /// it, up to three words that start as the box last typed in does: pressing one fills the box and goes on.
    fn words_typed(&self) -> Element<'_, Message> {
        let starts = |at: usize| self.fields[at].0.trim().to_lowercase();
        let grid = Self::boxes(|at| {
            let typed = starts(at);
            let wrong = !typed.is_empty() && !BIP39.lines().any(|word| word.starts_with(&typed));
            (self.typed_box(at), if wrong { style::now().warn } else { style::now().edge })
        });
        let (at, typed) = (self.typing, starts(self.typing));
        let fits = BIP39.lines().filter(|word| !typed.is_empty() && word.starts_with(&typed) && *word != typed);
        let offered = fits.take(3).map(|word| {
            button(text(word).font(style::MONO).size(14))
                .style(style::plain)
                .padding([7, 14])
                .on_press(Message::Suggested(at, word))
                .into()
        });
        column![grid, Row::with_children(offered).spacing(8)].spacing(14).into()
    }

    /// The passphrase chosen and typed again, how strong it is, and where the wallet's files are kept.
    fn passphrase_chosen(&self) -> Element<'_, Message> {
        let length = self.fields[0].0.chars().count();
        let lit = match length {
            0 => 0,
            n if n < LEAST => 1,
            n if n < 12 => 2,
            n if n < 24 => 3,
            _ => 4,
        };
        let meter = (0..4).map(|at| {
            let colour = if at < lit { style::now().ink } else { style::now().edge2 };
            container(space()).width(Length::Fill).height(3).style(style::fill(colour)).into()
        });
        let strength = if length < LEAST {
            said("first.pass.short", &[("least", &LEAST.to_string())])
        } else {
            word("first.pass.strength").to_owned()
        };
        let same = length > 0 && self.fields[0] == self.fields[1];
        let tick: Element<'_, Message> = if same {
            container(icon("check", 18.0, style::now().green)).padding([0, 10]).into()
        } else {
            space().into()
        };
        let path = container(text(self.folder.display().to_string()).font(style::MONO).size(13))
            .style(style::block(style::now().field, 12.0))
            .padding([12, 14])
            .width(Length::Fill);
        let narrow = column![
            self.secret("first.pass.one", 0, None),
            column![Row::with_children(meter).spacing(4), note(&strength)].spacing(8),
            self.secret("first.pass.two", 1, Some(tick)),
        ]
        .spacing(14)
        .max_width(440);
        column![narrow, column![cap("first.pass.folder"), path].spacing(8)].spacing(16).into()
    }

    /// The side list: every screen the wallet has, and how it stands with the chain.
    fn side(&self) -> Element<'_, Message> {
        let entry = |screen: Screen, name: &'static str, drawn: &'static str| {
            let current = self.screen == screen || screen == self.from && self.paying();
            let colour = if current { style::now().ink } else { style::now().muted };
            button(row![icon(drawn, 18.0, colour), text(word(name))].spacing(12).align_y(Alignment::Center))
                .style(style::nav(current))
                .padding([8, 11])
                .width(Length::Fill)
                .on_press(Message::Go(screen))
        };
        let group = |name: &'static str| container(cap(name)).padding(padding::top(10).left(12).bottom(4));
        let list = column![
            group("nav.group.wallet"),
            entry(Screen::Home, "nav.home", "home"),
            entry(Screen::Send, "nav.send", "up"),
            entry(Screen::Receive, "nav.receive", "down"),
            entry(Screen::Move, "nav.move", "swap"),
        ]
        .push(self.can("items").then(|| entry(Screen::Items, "items.title", "card")))
        .push(self.can("rule-list").then(|| entry(Screen::Rules, "rules.title", "key")))
        .push(entry(Screen::Activity, "nav.activity", "list"))
        .push(group("nav.group.app"))
        .push(entry(Screen::Settings, "nav.settings", "gear"))
        .push(entry(Screen::Help, "nav.help", "help"))
        .push(group("nav.group.node"))
        // Mining and Node are screens of a node that runs; until one does, Run a node.
        .push(self.runs().then(|| entry(Screen::Mining, "nav.mining", "pick")))
        .push(self.runs().then(|| entry(Screen::Node, "nav.node", "node")))
        .push((!self.runs()).then(|| entry(Screen::Node, "nav.run", "power")))
        .push(self.relays().then(|| entry(Screen::Relay, "nav.relay", "relay")))
        .spacing(2)
        .padding(padding::left(12).right(12));
        let line = container(space()).width(Length::Fill).height(1).style(style::fill(style::now().line));
        let state = column![line, self.state()].spacing(2).padding(padding::left(12).right(12));
        // What the lowest window has no room for scrolls; the state under it always shows.
        column![container(mark()).padding(padding::left(24).bottom(10)), scrollable(list).height(Length::Fill), state]
            .spacing(2)
            .padding(padding::top(24).bottom(20))
            .into()
    }

    /// The app once open: the side list of screens, then the screen under its title and the buttons every screen
    /// has.
    fn opened(&self) -> Element<'_, Message> {
        let round = |drawn: &'static str, pressed: Message| {
            button(icon(drawn, 18.0, style::now().ink))
                .style(style::plain)
                .width(40)
                .height(40)
                .padding(10)
                .on_press(pressed)
        };
        let title = match if self.paying() { self.from } else { self.screen } {
            Screen::Send => "nav.send",
            Screen::Receive => "nav.receive",
            Screen::Move => "move.title",
            Screen::Items => "items.title",
            Screen::Rules => "rules.title",
            Screen::Activity => "nav.activity",
            Screen::Node if self.runs() => "nav.node",
            Screen::Node => "nav.run",
            Screen::Mining => "nav.mining",
            Screen::Relay => "nav.relay",
            Screen::Settings => "nav.settings",
            Screen::Help => "nav.help",
            _ => "nav.home",
        };
        let head = row![
            text(word(title)).size(24).font(style::BOLD).color(style::now().head).width(Length::Fill),
            round("eye", Message::Hide),
            round("lock", Message::Lock),
            round("help", Message::Go(Screen::Help)),
        ]
        .spacing(12)
        .height(84)
        .align_y(Alignment::Center);
        let screen = match self.screen {
            Screen::Receive => self.receive(),
            Screen::Send => self.send(),
            Screen::Move => self.moving(),
            Screen::Items => self.items_page(),
            Screen::Rules => self.rules_page(),
            Screen::Activity => self.listed(),
            Screen::Node if self.runs() => self.node_on(),
            Screen::Node => self.run_off(),
            Screen::Mining => self.mining(),
            Screen::Relay => self.relay(),
            Screen::Settings => self.settings(),
            Screen::Help => self.help(true),
            Screen::Sending | Screen::Sent | Screen::Failed => self.sending(),
            _ => self.home(),
        };
        let failed = self.screen == Screen::Failed;
        let error = self
            .error
            .clone()
            .filter(|_| !failed && !self.changing.0)
            .map(|error| text(error).color(style::now().warn));
        // The title, and Activity's filter, stay put while the page under them scrolls.
        let pinned = (self.screen == Screen::Activity).then(|| self.shown_tabs());
        let top = column![head].push(pinned).padding(padding::left(40).right(40).bottom(16)).max_width(1080);
        let screen = column![screen].push(error).spacing(24).max_width(1080);
        let page = column![top, scrollable(screen.padding(padding::left(40).right(40).bottom(40)))];
        let whole = row![
            container(self.side()).style(style::side).width(232).height(Length::Fill),
            container(page).width(Length::Fill),
        ];
        match self.dialog() {
            Some(dialog) => stack![whole, opaque(container(center(dialog)).style(style::veil).padding(16))].into(),
            None => whole.into(),
        }
    }

    /// The dialog over the screen, if one is open: a site's request is above any other.
    fn dialog(&self) -> Option<Element<'_, Message>> {
        self.site.as_ref().map_or_else(|| self.own_dialog(), |site| Some(self.site_asking(site)))
    }

    /// Whether the person is at a payment, or in a dialog of the app's own.
    fn at_hand(&self) -> bool {
        let typed = self.forming() && self.fields.iter().any(|field| !field.0.is_empty());
        typed
            || matches!(self.screen, Screen::Sending | Screen::Failed)
            || self.rules.busy()
            || self.own_dialog().is_some()
    }

    /// The app's own dialog, if one is open.
    fn own_dialog(&self) -> Option<Element<'_, Message>> {
        let relay = self.relay.asking.as_ref().filter(|_| self.screen == Screen::Relay);
        Some(match (relay, self.editing) {
            (Some(on), _) => self.relay_asking(on),
            _ if self.asking => self.asking(),
            (_, Some(which)) => self.card_editing(which),
            _ if self.changing.0 => self.changing(),
            _ if self.another.0 => self.another(),
            _ => return self.items_dialog().or_else(|| self.cancel.as_ref().map(|asking| self.cancel_asking(asking))),
        })
    }

    /// How the wallet stands with the chain, on every screen: its state, the block, the peers or relays, the network.
    fn state(&self) -> Column<'_, Message> {
        // How the wallet stands with the chain, on every screen.
        let (state, lit) = match self.chain {
            Chain::Reading(..) => ("state.catching_up", style::now().dim),
            Chain::Read(_) if !self.read() => ("state.reading", style::now().dim),
            Chain::Read(_) => ("state.up_to_date", style::now().green),
            Chain::Unreachable => ("state.unreachable", style::now().warn),
            Chain::TooOld => ("state.too_old", style::now().warn),
            Chain::Outdated => ("state.outdated", style::now().warn),
        };
        let quiet = |said: String| text(said).size(13).color(style::now().dim);
        let block = match self.chain {
            Chain::Read(height) | Chain::Reading(Some(height), _) => {
                Some(format!("{} {}", word("state.block"), grouped(height)))
            }
            _ => None,
        };
        let relays = self.folder.join("store").with_extension("relays").exists();
        // With a node of its own the wallet reads through it, not through relays.
        let relays = (relays && block.is_some() && self.node.0.is_none()).then(|| word("state.relays").to_owned());
        let parts: Vec<String> = [block, relays].into_iter().flatten().collect();
        // This computer's node, apart from the wallet: how far it has fetched while behind, else its peers.
        let seen = &self.node.2;
        let all = match self.chain {
            Chain::Read(height) | Chain::Reading(Some(height), _) => Some(height),
            _ => None,
        };
        let node = self.node.0.is_some().then(|| match seen.height.zip(all).filter(|(own, all)| own < all) {
            Some((own, all)) => said("state.node.behind", &[("height", &grouped(own)), ("all", &grouped(all))]),
            None => match seen.peers {
                Some(1) => word("state.node.peer").to_owned(),
                Some(peers) => said("state.node.peers", &[("n", &peers.to_string())]),
                None => word("state.node.starting").to_owned(),
            },
        });
        // While an update is needed, nothing is called up to date beside it.
        let state = (!self.old || state != "state.up_to_date").then(|| {
            row![container(space()).width(8).height(8).style(style::fill(lit)), text(word(state)).size(13)]
                .spacing(8)
                .align_y(Alignment::Center)
        });
        column![]
            .push(state)
            .push(self.old.then(|| {
                button(text(word("update.needed")).size(13))
                    .style(style::plain)
                    .padding([8, 14])
                    .on_press(Message::Download)
            }))
            .push((!parts.is_empty()).then(|| quiet(parts.join(" · "))))
            .push(node.map(quiet))
            .push(quiet(word("state.network.test").to_owned()))
            .spacing(6)
            .padding(padding::top(16).left(12))
    }

    /// Send: the payment's fields, and beside them its review with the button that sends it.
    fn send(&self) -> Element<'_, Message> {
        let to = self.fields[0].0.trim();
        let public = wallet::public(to);
        let several = !self.people.is_empty();
        let field = |at: usize, hint: &'static str| {
            text_input(hint, &self.fields[at].0)
                .on_input(move |typed| Message::Typed(at, Secret(typed)))
                .on_submit(Message::Next)
                .style(style::field)
                .padding([12, 14])
        };
        let small = |name: &'static str, message: Message| {
            button(text(word(name)).size(13)).style(style::plain).padding([6, 12]).on_press(message)
        };
        let typed = wallet::units(&self.fields[1].0);
        let available = self.available().map(|have| format!("{} {}", wallet::coins(have), word("send.available")));
        let optional = text(word("send.optional")).size(13).color(style::now().dim);
        let form = column![]
            .push(self.people_listed())
            .push(
                column![
                    column![
                        row![cap("send.to"), space().width(Length::Fill), small("send.paste", Message::Paste)]
                            .align_y(Alignment::Center),
                        field(0, word("send.to.hint")).font(style::MONO),
                    ]
                    .spacing(8),
                    column![
                        row![cap("send.amount"), space().width(Length::Fill)]
                            .push(available.map(|available| text(available).size(13).color(style::now().dim)))
                            .align_y(Alignment::Center)
                            .spacing(12),
                        row![
                            field(1, ""),
                            text(word("unit.nlz")).color(style::now().dim),
                            small("send.all", Message::All)
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    ]
                    .push(self.short().map(|short| text(short).color(style::now().warn)))
                    .spacing(8),
                ]
                .spacing(24),
            )
            .push((!public).then(|| {
                column![row![cap("send.memo"), space().width(Length::Fill), optional], field(2, "")].spacing(8)
            }))
            .push((!public).then(|| self.person_button()))
            .push(public.then(|| text(word("send.public")).color(style::now().head)))
            .push((public && !several && self.public_pay.1).then(|| self.paid_from()))
            .spacing(24);
        let payment = self.payment();
        let kind = if public { "balance.public" } else { "balance.private" };
        let amount = |units: Option<u64>| {
            units.map_or_else(String::new, |units| format!("{} {}", wallet::coins(units), word("unit.nlz")))
        };
        // The fee is the wallet's once it has said it; until then the most it can be.
        let fee = payment.as_ref().and_then(|payment| self.fee(payment));
        let typed = if self.listed_alone() { Some(0) } else { typed };
        let typed = typed.and_then(|typed| typed.checked_add(self.owed()));
        let total = |fee: u64| typed.and_then(|typed| typed.checked_add(fee));
        let up_to = |units| said("send.fee.most", &[("fee", &amount(Some(units)))]);
        let (fee, total) = if let Some(fee) = fee {
            (amount(Some(fee)), amount(total(fee)))
        } else {
            (up_to(self.most()), total(self.most()).map_or_else(String::new, up_to))
        };
        let refused = self.refused();
        let review = column![
            cap("send.review"),
            self.paid_to(to),
            line("send.amount", amount(typed)),
            line("send.fee", fee),
            line("send.total", total),
            line("send.kind", word(kind).to_owned()),
            line(
                "send.wait",
                word(payment.as_ref().map_or("send.wait.private", |payment| Self::made(payment).1)).to_owned()
            ),
        ]
        .push(self.moves_first())
        .push(self.passphrase())
        .push(
            button(text(word("nav.send")))
                .style(style::act)
                .padding([11, 20])
                .width(Length::Fill)
                .on_press_maybe(self.sendable(payment.is_some()).then_some(Message::Next)),
        )
        .push(refused.map(|refused| text(refused.to_owned()).size(13).color(style::now().warn)))
        .push(payment.is_none().then(|| self.missing().map(|missing| note(word(missing)))).flatten())
        .spacing(14);
        column![
            row![
                container(form).style(style::card).padding(24).width(Length::FillPortion(3)),
                container(review).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Why a payment was refused, and the passphrase to send it again.
    fn why(&self) -> Column<'_, Message> {
        let pass = self.passphrase();
        if self.unrelayed() {
            return column![note(word("failed.direct.note")), pass].spacing(16);
        }
        let why = self.failure.as_ref().filter(|_| !self.untaken()).map(|refusal| refusal.message.clone());
        column![]
            .push(why.map(|why| text(why).font(style::MONO).size(13).color(style::now().warn)))
            .push(pass)
            .spacing(8)
    }

    /// How the wallet makes `payment`, and how long it takes: signed alone when the public coins pay in the open,
    /// else proven.
    fn made(payment: &Payment) -> (&'static str, &'static str) {
        if payment.public && !payment.to.is_empty() {
            ("send.step.sign", "send.wait.public")
        } else {
            ("send.step.two", "send.wait.private")
        }
    }

    /// Whether the payment may be mined though the wallet met an error after it: what left is never sent again.
    fn waits(&self) -> bool {
        self.failure.as_ref().is_some_and(|refusal| ["waits", "some", "none"].contains(&refusal.code.as_str()))
    }

    /// A payment's state as a title and a line. "Nothing left your wallet" is said only of the refusals that come
    /// before a payment leaves; of any other the person is sent to Activity before sending again.
    fn standing(&self) -> (String, &'static str) {
        const BEFORE: [&str; 8] = ["unread", "funds", "moving", "address", "amount", "memo", "processor", "outdated"];
        let code = self.failure.as_ref().map_or("", |refusal| refusal.code.as_str());
        let (title, lead) = match self.screen {
            Screen::Sending => {
                return (format!("{} {}", word("send.progress"), clock(self.payment.1)), word("send.keep_open"));
            }
            Screen::Sent => ("sent.title", "sent.lead"),
            _ if code == "some" => ("sent.some.title", "sent.some.lead"),
            _ if self.waits() => ("waits.title", "waits.lead"),
            _ if self.untaken() => ("failed.title", "failed.busy.lead"),
            _ if self.unrelayed() => ("failed.title", "failed.relays.lead"),
            _ if BEFORE.contains(&code) => ("failed.title", "failed.lead"),
            _ => ("failed.title", "failed.node.lead"),
        };
        (word(title).to_owned(), word(lead))
    }

    /// The buttons under a payment that is sent, refused or may be mined yet; `moved` for one between the balances.
    fn onward(&self, moved: bool) -> Option<Row<'_, Message>> {
        // Sent again, a payment takes the passphrase again.
        let typed = (!self.fields[3].0.is_empty()).then_some(());
        let again = || {
            button(text(word("failed.again")))
                .style(style::act)
                .padding([12, 20])
                .on_press_maybe(typed.map(|()| Message::Next))
        };
        match self.screen {
            Screen::Sent => Some(row![
                button(text(word(if moved { "sent.again" } else { "sent.another" })))
                    .style(style::act)
                    .padding([12, 20])
                    .on_press(Message::Go(self.from))
            ]),
            // It may be mined yet: nothing here sends it again.
            Screen::Failed if self.waits() => Some(row![
                button(text(word("waits.activity")))
                    .style(style::act)
                    .padding([12, 20])
                    .on_press(Message::Go(Screen::Activity))
            ]),
            // Too few relays: sent to the node unhidden only when the person asks, for this payment alone.
            Screen::Failed if self.unrelayed() => Some(
                row![
                    again(),
                    button(text(word("failed.direct")))
                        .style(style::plain)
                        .padding([12, 20])
                        .on_press_maybe(typed.map(|()| Message::Direct)),
                ]
                .spacing(12),
            ),
            Screen::Failed => Some(
                row![
                    again(),
                    button(text(word("failed.change"))).style(style::plain).padding([12, 20]).on_press(Message::Change),
                ]
                .spacing(12),
            ),
            _ => None,
        }
    }

    /// A payment on its way, sent, or refused: its steps, what to do next, and the payment.
    fn sending(&self) -> Element<'_, Message> {
        let ((payment, seconds), fee) = (&self.payment, self.paid);
        let (title, lead) = self.standing();
        let failed = self.screen == Screen::Failed && !self.waits();
        // The wallet gets the payment ready, proves it (or signs it, when the public coins pay in the open) and sends
        // it, telling each step as it begins; a refused one stays at the step it was refused in.
        let done = if self.screen == Screen::Sent { 3 } else { self.at };
        let (second, wait) = Self::made(payment);
        // How long the proof takes is said until it is made.
        let time = match done {
            0 | 1 => word(wait).to_owned(),
            2 => String::new(),
            _ => clock(*seconds),
        };
        let steps = [
            ("send.step.one", String::new()),
            (second, time),
            ("send.step.three", String::new()),
            ("send.step.four", String::new()),
        ];
        let steps = steps.into_iter().enumerate().map(|(at, (name, time))| {
            let (mark, colour) = match at.cmp(&done) {
                std::cmp::Ordering::Less => ("\u{25cf}", style::now().green),
                std::cmp::Ordering::Equal if failed => ("\u{25cf}", style::now().warn),
                std::cmp::Ordering::Equal => ("\u{25cf}", style::now().ink),
                std::cmp::Ordering::Greater => ("\u{25cb}", style::now().dim),
            };
            let name = if at == done && failed { "failed.step" } else { name };
            let time = if at == done && failed { String::new() } else { time };
            row![
                text(mark).color(colour).width(16),
                text(word(name)).width(Length::Fill),
                text(time).size(13).color(style::now().dim)
            ]
            .spacing(12)
            .into()
        });
        let amount = format!("{} {}", wallet::coins(payment.total()), word("unit.nlz"));
        // A move between the wallet's own balances is no payment, here as on the screen it came from.
        let moved = self.from == Screen::Move;
        let refused = failed.then(|| self.why());
        // Stopped part way: what is left, and of a list who is still unpaid.
        let parted = |refusal: &&Refusal| ["some", "none"].contains(&refusal.code.as_str());
        let some = self.failure.as_ref().filter(|_| self.screen == Screen::Failed).filter(parted);
        let some = some.map(|refusal| text(refusal.message.clone()).size(13).color(style::now().warn));
        let progress = column![
            text(title).size(24).color(style::now().head),
            text(lead).color(style::now().muted),
            text(amount).size(34).color(style::now().head),
            Column::with_children(steps).spacing(12),
        ]
        .push(self.sent.1.filter(|_| self.screen == Screen::Sent).map(|relays| {
            text(told(relays)).color(if relays.confirmed { style::now().green } else { style::now().muted })
        }))
        .push(refused)
        .push(some)
        .push(self.onward(moved))
        .spacing(20);
        // A move into the private balance has no address: the balance it lands in stands for one.
        let to = if payment.to.is_empty() {
            line("send.to", word(payment.into()).to_owned())
        } else {
            people::to_line(&payment.to, payment.others.len() + 1)
        };
        let most = || said("send.fee.most", &[("fee", &wallet::coins(payment.most()))]);
        let card = column![
            text(word(if moved { "send.move" } else { "send.payment" }))
                .size(16)
                .font(style::BOLD)
                .color(style::now().head),
            to,
            line("send.amount", wallet::coins(payment.total())),
            line("send.fee", fee.map_or_else(most, wallet::coins)),
            line("send.kind", word(payment.into()).to_owned()),
        ]
        .push((!payment.memo.is_empty() && payment.others.is_empty()).then(|| line("send.memo", payment.memo.clone())))
        .spacing(14);
        row![
            container(progress).style(style::card).padding(24).width(Length::FillPortion(3)),
            container(card).style(style::card).padding(24).width(Length::FillPortion(2)),
        ]
        .spacing(24)
        .into()
    }

    /// Move: which way, the amount from one balance, what the other holds, what links two addresses, and the review.
    fn moving(&self) -> Element<'_, Message> {
        let (from, to) =
            if self.shielding { ("balance.public", "balance.private") } else { ("balance.private", "balance.public") };
        let nlz = |units: u64| format!("{} {}", wallet::coins(units), word("unit.nlz"));
        let way = |shielding: bool, name: &'static str| {
            settings::way(self.shielding == shielding, word(name).to_owned(), Message::Direction(shielding))
        };
        let (private, public) = self.balances.clone().unwrap_or_default();
        let holds = format!("{} {}", word("move.holds"), if self.shielding { private } else { public });
        let available = self.available().map(|have| format!("{} {}", wallet::coins(have), word("send.available")));
        let small = |said: String| text(said.to_uppercase()).font(style::MONO).size(11).color(style::now().dim);
        let side = |drawn: &'static str, name: &'static str| {
            container(row![icon(drawn, 16.0, style::now().ink), text(word(name))].spacing(8).align_y(Alignment::Center))
                .style(style::pill)
                .padding([8, 14])
        };
        let unit = || text(word("unit.nlz")).color(style::now().dim);
        let amount = text_input("0", &self.fields[1].0)
            .on_input(|typed| Message::Typed(1, Secret(typed)))
            .on_submit(Message::Next)
            .style(style::bare)
            .size(24)
            .align_x(Alignment::End)
            .width(220);
        let all = button(text(word("send.all")).size(13)).style(style::plain).padding([6, 14]).on_press(Message::All);
        let (leaves, arrives) = if self.shielding { ("globe", "shield") } else { ("shield", "globe") };
        let from_half = column![
            row![cap("move.from"), space().width(Length::Fill)].push(available.map(small)),
            row![side(leaves, from), space().width(Length::Fill), amount, unit()]
                .spacing(12)
                .align_y(Alignment::Center),
            row![space().width(Length::Fill), all],
        ]
        .push(self.short().map(|short| text(short).size(13).color(style::now().warn)))
        .spacing(12);
        let arriving = if self.fields[1].0.is_empty() { "0" } else { &self.fields[1].0 };
        let to_half = column![
            row![cap("move.to"), space().width(Length::Fill), small(holds)],
            row![
                side(arrives, to),
                space().width(Length::Fill),
                text(arriving).size(24).color(style::now().dim),
                unit()
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(12);
        let rule = || container(space()).style(style::fill(style::now().edge)).height(1).width(Length::Fill);
        let down = container(icon("down", 14.0, style::now().dim)).style(style::ring).center_x(28).center_y(28);
        let pair = column![
            container(from_half).padding(24),
            row![rule(), down, rule()].align_y(Alignment::Center),
            container(to_half).padding(24),
        ];
        let form = column![
            row![
                container(row![way(true, "move.shield"), way(false, "move.unshield")]).style(style::track).padding(3),
                asked("move.linked"),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            container(pair).style(style::card),
        ]
        .spacing(20);
        let payment = self.payment();
        let fee = payment
            .as_ref()
            .and_then(|payment| self.fee(payment))
            .map_or_else(|| said("send.fee.most", &[("fee", &nlz(self.most()))]), nlz);
        let refused = self.refused();
        let review = column![
            cap("send.review"),
            line("move.from", word(from).to_owned()),
            line("move.to", word(to).to_owned()),
            line("send.amount", wallet::units(&self.fields[1].0).map_or_else(String::new, nlz)),
            line("send.fee", fee),
            line("send.wait", word("send.wait.private").to_owned()),
        ]
        .push(self.moves_first())
        .push(self.passphrase())
        .push(
            button(text(word("nav.move")))
                .style(style::act)
                .padding([11, 20])
                .width(Length::Fill)
                .on_press_maybe(self.sendable(payment.is_some()).then_some(Message::Next)),
        )
        .push(refused.map(|refused| text(refused.to_owned()).size(13).color(style::now().warn)))
        .push(payment.is_none().then(|| self.missing().map(|missing| note(word(missing)))).flatten())
        .push(self.move_now_button())
        .spacing(14);
        column![
            row![
                container(form).width(Length::FillPortion(3)),
                container(review).style(style::card).padding(24).width(Length::FillPortion(2)),
            ]
            .spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// Activity: the lines, filtered, each its kind, block, state and amount; the one opened beside them.
    fn listed(&self) -> Element<'_, Message> {
        let (_, shown, picked) = &self.activity;
        let entries: Vec<&wallet::Entry> = self.lines().collect();
        let when = |entry: &wallet::Entry| {
            entry.block.map_or_else(String::new, |block| format!("{} {block}", word("activity.block")))
        };
        let head = |name: &'static str| cap(name);
        let lines = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| match shown {
                Shown::All => true,
                Shown::In => entry.came,
                Shown::Out => !entry.came,
                Shown::Waiting => !over(entry),
            })
            .map(|(at, entry)| {
                let lit = if entry.came { style::now().green } else { style::now().dim };
                let ring = container(icon(drawn(entry), 18.0, lit)).style(style::ring).center_x(40).center_y(40);
                let pill = container(text(stands(entry)).size(12).color(if over(entry) {
                    style::now().dim
                } else {
                    style::now().ink
                }))
                .style(style::pill)
                .padding([2, 10]);
                let line = row![
                    row![ring, column![text(entry.title()), beneath(self.under(entry))]]
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .width(Length::FillPortion(4)),
                    text(when(entry)).width(Length::FillPortion(2)),
                    container(pill).width(STATE),
                    text(self.signed(entry))
                        .color(if entry.came { style::now().green } else { style::now().ink })
                        .width(AMOUNT)
                        .align_x(Alignment::End),
                ]
                .align_y(Alignment::Center)
                .spacing(12);
                button(line)
                    .style(style::nav(*picked == Some(at)))
                    .padding([10, 12])
                    .width(Length::Fill)
                    .on_press(Message::Pick(at))
                    .into()
            });
        let list = column![].push((!self.fresh.1).then(|| note(word("activity.reading"))));
        let list = list
            .push(
                column![
                    row![
                        head("activity.detail").width(Length::FillPortion(4)),
                        head("activity.col.when").width(Length::FillPortion(2)),
                        head("activity.col.state").width(STATE),
                        head("send.amount").width(AMOUNT).align_x(Alignment::End),
                    ]
                    .padding([0, 12])
                    .spacing(12),
                    Column::with_children(lines).spacing(4),
                ]
                .spacing(16),
            )
            .spacing(16);
        let opened = picked.and_then(|at| entries.get(at)).map(|entry| self.detail(entry));
        column![
            row![container(list).style(style::card).padding(24).width(Length::FillPortion(5))].push(opened).spacing(24),
        ]
        .spacing(24)
        .into()
    }

    /// The payment opened in Activity, all the wallet says of it.
    fn detail<'a>(&'a self, entry: &'a wallet::Entry) -> Element<'a, Message> {
        container(
            column![text(word("activity.detail")).size(16).font(style::BOLD).color(style::now().head)]
                .push((entry.amount > 0).then(|| {
                    text(format!("{} {}", self.signed(entry), word("unit.nlz"))).size(28).color(style::now().head)
                }))
                .push(line("send.kind", entry.title()))
                .push(entry.thing.as_ref().map(|thing| {
                    column![]
                        .push(thing.token.as_ref().map(|token| line("activity.token", self.of_token(token))))
                        .push((!thing.issuer.is_empty()).then(|| line("activity.issuer", short(&thing.issuer))))
                        .push((thing.price > 0).then(|| {
                            let price = self.amount(wallet::coins(thing.price));
                            line("activity.price", format!("{price} {}", word("unit.nlz")))
                        }))
                        .spacing(14)
                }))
                // What went out, the wallet's list does not say from which balance.
                .push(entry.came.then(|| {
                    let into = if entry.to_public() { "balance.public" } else { "balance.private" };
                    line("activity.detail.into", word(into).to_owned())
                }))
                .push((!entry.memo.is_empty()).then(|| line("send.memo", entry.memo.clone())))
                .push(entry.relays.map(|relays| note(&told(relays))))
                .push(entry.block.map(|block| line("activity.block", block.to_string())))
                .push((entry.cancel == Cancel::Can).then(|| {
                    button(text(word("cancel.yes")))
                        .style(style::plain)
                        .padding([10, 16])
                        .on_press(Message::Cancel(cancel::Step::Ask(entry.clone())))
                }))
                .spacing(14),
        )
        .style(style::card)
        .padding(24)
        .width(Length::FillPortion(3))
        .into()
    }

    /// Activity's filter: all, in, out, or waiting.
    fn shown_tabs(&self) -> Element<'_, Message> {
        let shown = self.activity.1;
        let tab = |which: Shown, name: &'static str| {
            button(text(word(name))).style(style::seg(shown == which)).padding([7, 18]).on_press(Message::Show(which))
        };
        let tabs = row![
            tab(Shown::All, "activity.all"),
            tab(Shown::In, "activity.in"),
            tab(Shown::Out, "activity.out"),
            tab(Shown::Waiting, "activity.state.waiting"),
        ];
        row![container(tabs).style(style::track).padding(3)].into()
    }

    /// What `key` says of a wallet still reading, and how far it has read.
    fn reading(&self, key: &'static str) -> String {
        let far = match self.chain {
            Chain::Reading(Some(at), Some(end)) => {
                said("home.reading.of", &[("at", &grouped(at)), ("end", &grouped(end.max(at)))])
            }
            Chain::Reading(Some(at), None) => said("home.reading.at", &[("at", &grouped(at))]),
            _ => return word(key).to_owned(),
        };
        format!("{} {far}", word(key))
    }

    /// Home: the private balance and the public one, a card each, side by side.
    fn home(&self) -> Element<'_, Message> {
        let state = match self.chain {
            Chain::Reading(..) if self.balances.is_none() => Some(note(&self.reading("home.reading"))),
            Chain::Unreachable => Some(note(word("home.unreachable"))),
            Chain::TooOld => Some(note(word("home.too_old"))),
            Chain::Outdated => Some(note(word("home.outdated"))),
            _ if !self.read() => Some(note(&self.reading("home.stale"))),
            _ => None,
        };
        // A reward is in no balance until it matures: a miner sees it here from the block that found it.
        let mining = self
            .mining
            .as_ref()
            .map(|(amount, at)| said("home.mining", &[("amount", amount), ("block", &at.to_string())]));
        // Coins in a pool too old to spend from are in no balance: said here, or they would seem lost.
        let said_older = if self.moves.1 { "home.renewing" } else { "home.older" };
        let older =
            self.older.as_ref().filter(|_| self.later.is_none()).map(|older| said(said_older, &[("amount", older)]));
        let mining = match (mining, older) {
            (Some(mining), Some(older)) => Some(format!("{mining}\n{older}")),
            (mining, older) => mining.or(older),
        };
        // Coins still moving with a time to be ready by: what a payment can spend now, and what is still moving.
        let split = self.later.as_ref().map(|(ready, still, seconds)| {
            let nlz = |amount: &str| format!("{} {}", self.amount(amount.to_owned()), word("unit.nlz"));
            // Coins due move while the wallet does so, or when it is next opened: only those not yet due have a time.
            let moving = match self.moves {
                (_, true) => said("home.moving.now", &[("amount", &nlz(still))]),
                (1.., _) => said("home.moving.due", &[("amount", &nlz(still))]),
                _ => said("home.moving.value", &[("amount", &nlz(still)), ("wait", &soon(*seconds))]),
            };
            (nlz(ready), moving)
        });
        // What the private balance holds that a payment cannot spend yet, under its card.
        let split =
            split.map(|(ready, moving)| column![line("home.ready", ready), line("home.moving", moving)].spacing(8));
        let mining = mining.map(|mining| text(mining).size(13).color(style::now().head));
        let under = (split.is_some() || mining.is_some()).then(|| {
            container(column![].push(split).push(mining).spacing(12))
                .style(style::card)
                .padding([16, 22])
                .width(Length::Fill)
        });
        let both = row![
            column![self.card(0, true)].push(under).spacing(12).width(Length::Fill),
            column![self.card(1, true)].width(Length::Fill),
        ];
        let tile = |screen: Screen, name: &'static str, drawn: &'static str| {
            let shown =
                row![icon(drawn, 20.0, style::now().green), text(word(name))].spacing(12).align_y(Alignment::Center);
            button(container(shown).center_x(Length::Fill).center_y(Length::Fill))
                .style(style::tile)
                .width(Length::Fill)
                .height(64)
                .on_press(Message::Go(screen))
        };
        let tiles = row![
            tile(Screen::Send, "nav.send", "up"),
            tile(Screen::Receive, "nav.receive", "down"),
            tile(Screen::Move, "nav.move", "swap"),
        ];
        let recent = self.lines().next().is_some().then(|| {
            let all = row![text(word("home.all")), icon("right", 18.0, style::now().ink)]
                .spacing(8)
                .align_y(Alignment::Center);
            let all = button(all).style(style::plain).padding([9, 18]).on_press(Message::Go(Screen::Activity));
            let above = row![
                text(word("home.recent")).size(16).font(style::BOLD).color(style::now().head).width(Length::Fill),
                all
            ]
            .align_y(Alignment::Center);
            let rule = || container(space()).width(Length::Fill).height(1).style(style::fill(style::now().line)).into();
            let lines = self.lines().take(4).map(|entry| self.listing(entry));
            let lines: Vec<Element<'_, Message>> = lines.flat_map(|line| [rule(), line]).skip(1).collect();
            column![above, Column::with_children(lines)].spacing(4)
        });
        column![].push(state).push(both.spacing(24)).push(tiles.spacing(16)).push(recent).spacing(24).into()
    }

    /// Activity's lines, the payments arriving first.
    fn lines(&self) -> impl Iterator<Item = &wallet::Entry> {
        self.arriving.iter().filter(|entry| entry.came).chain(&self.activity.0)
    }

    /// A payment as a line of a list: its kind's icon in a ring, what it was with its memo and block, and its amount
    /// over its state.
    fn listing(&self, entry: &wallet::Entry) -> Element<'_, Message> {
        let lit = if entry.came { style::now().green } else { style::now().dim };
        let ring = container(icon(drawn(entry), 18.0, lit)).style(style::ring).center_x(40).center_y(40);
        let block = entry.block.map(|block| format!("{} {}", word("activity.block"), grouped(block)));
        let under: Vec<String> =
            [Some(self.under(entry)).filter(|said| !said.is_empty()), block].into_iter().flatten().collect();
        row![
            ring,
            column![text(entry.title()), beneath(under.join(" \u{b7} "))].width(Length::Fill),
            column![
                text(self.signed(entry)).color(if entry.came { style::now().green } else { style::now().ink }),
                text(stands(entry)).size(13).color(if over(entry) { style::now().dim } else { style::now().ink }),
            ]
            .align_x(Alignment::End),
        ]
        .spacing(16)
        .padding([12, 0])
        .align_y(Alignment::Center)
        .into()
    }

    /// What a payment did to a balance, with its sign: nothing for a token or an NFT that came with no payment.
    fn signed(&self, entry: &wallet::Entry) -> String {
        let sign = if entry.came { "+" } else { "\u{2212}" };
        if entry.amount == 0 { String::new() } else { self.amount(format!("{sign}{}", wallet::coins(entry.amount))) }
    }

    /// What a payment's line says under its kind: how many relays signed it, or its memo; of a token how much, and of it
    /// and an NFT the issuer.
    fn under(&self, entry: &wallet::Entry) -> String {
        match (entry.relays, &entry.thing) {
            (Some(relays), _) => told(relays),
            (None, Some(thing)) => {
                let token = thing.token.as_ref().map(|token| self.of_token(token));
                // None of what the wallet does not know.
                let issuer = (!thing.issuer.is_empty()).then(|| short(&thing.issuer));
                token.into_iter().chain(issuer).collect::<Vec<_>>().join(" \u{b7} ")
            }
            (None, None) => entry.memo.clone(),
        }
    }

    /// A token's coins, `240 Oars`: the amount alone where the wallet found nothing in the name to show.
    fn of_token(&self, (amount, name): &(String, String)) -> String {
        format!("{} {name}", self.amount(amount.clone())).trim_end().to_owned()
    }

    /// An amount as the screen shows it: dots once amounts are hidden.
    fn amount(&self, amount: String) -> String {
        if self.amounts == Amounts::Hidden { "\u{2022}\u{2022}\u{2022}\u{2022}".to_owned() } else { amount }
    }

    /// Receive: the full private address, shortened, and the public one, each with Copy, and the public one's QR
    /// code.
    fn receive(&self) -> Element<'_, Message> {
        let Some((private, public, code)) = &self.addresses else {
            return column![].into();
        };
        let way = |asked: Asked, name: &'static str| {
            let chosen = matches!(self.asked, Asked::Public) == matches!(asked, Asked::Public);
            button(text(word(name))).style(style::seg(chosen)).padding([7, 18]).on_press(Message::Ask(asked))
        };
        let ways = row![way(Asked::Private { full: false }, "balance.private"), way(Asked::Public, "balance.public")];
        let (title, address) = match self.asked {
            Asked::Private { .. } => ("receive.private.title", private),
            Asked::Public => ("receive.public.title", public),
        };
        let code = code.as_ref().filter(|_| self.asked == Asked::Public);
        // A request for the amount typed is what is copied and coded, once there is one.
        let asked = self.request.as_ref();
        let code = asked.map_or(code, |(_, code)| code.as_ref());
        let code =
            code.map(|code| container(qr_code(code).cell_size(4).style(style::code)).style(style::paper).padding(16));
        let (copied, title) = match asked {
            Some((request, _)) => (request.clone(), "receive.request"),
            None => (address.clone(), title),
        };
        let copy = if asked.is_some() { "receive.request.copy" } else { "receive.copy" };
        let copy = button(row![icon("copy", 16.0, style::now().on_green), text(word(copy))].spacing(10))
            .style(style::act)
            .padding([12, 22])
            .on_press(Message::Copy(copied));
        let new = button(row![icon("plus", 16.0, style::now().ink), text(word("receive.new")).size(14)].spacing(8))
            .style(style::inside)
            .padding([8, 16])
            .on_press(Message::NewAddress);
        let full = match self.asked {
            Asked::Private { full: false } => Some(
                button(text(word("receive.full")))
                    .style(style::plain)
                    .padding([10, 18])
                    .on_press(Message::Ask(Asked::Private { full: true })),
            ),
            _ => None,
        };
        let whole = (self.asked == Asked::Private { full: true }).then(|| {
            text(address.clone()).font(style::MONO).size(12).color(style::now().muted).wrapping(text::Wrapping::Glyph)
        });
        let shown = column![]
            .push(code)
            .push(cap(title))
            .push(text(short(address)).font(style::MONO).size(15))
            .spacing(14)
            .align_x(Alignment::Center);
        let card = column![
            row![container(ways).style(style::track).padding(3), space().width(Length::Fill)]
                .push(self.can("new-address").then_some(new))
                .align_y(Alignment::Center),
            container(shown).center_x(Length::Fill).padding(24),
            row![copy].push(full).spacing(12),
        ]
        .push(whole)
        .spacing(20);
        let field = |at: usize, hint: &'static str, end: Option<&'static str>| {
            let typed = text_input(word(hint), &self.fields[at].0)
                .on_input(move |typed| Message::Typed(at, Secret(typed)))
                .style(style::bare)
                .padding([8, 0]);
            let end = end.map(|end| text(word(end)).font(style::MONO).size(12).color(style::now().dim));
            container(row![typed].push(end).spacing(12).align_y(Alignment::Center))
                .style(style::block(style::now().field, 12.0))
                .padding([4, 14])
        };
        let ask = column![cap("receive.ask"), field(0, "receive.ask.amount", Some("unit.nlz"))]
            .push((self.asked != Asked::Public).then(|| field(1, "receive.ask.memo", None)))
            .spacing(14);
        // Who waits for a public payment sees it here as the relays confirm it.
        let came = || self.arriving.iter().filter(|entry| entry.came);
        let arriving = came().next().is_some().then(|| {
            container(Column::with_children(came().map(|entry| self.listing(entry))))
                .style(style::card)
                .padding([12, 24])
                .width(Length::Fill)
        });
        if !self.can("request") {
            let card = container(card).style(style::card).padding(24);
            return column![card].push(arriving).spacing(24).max_width(560).into();
        }
        let cards = row![
            container(card).style(style::card).padding(24).width(Length::FillPortion(3)),
            container(ask).style(style::card).padding(24).width(Length::FillPortion(2)),
        ];
        column![cards.spacing(24)].push(arriving).spacing(24).into()
    }
}

/// Which of the wallet's addresses Receive shows, and for the private one whether in full.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    Private { full: bool },
    Public,
}

/// Ends what the app started. The wallet's service first: no wallet stays open behind an app that has quit. The node
/// saves its chain where it can (`node::end`); `run` still says it was on, so the next run starts it again.
fn end(service: Option<Arc<Service>>, node: Option<std::process::Child>) {
    if let Some(service) = service {
        service.stop();
    }
    if let Some(mut node) = node {
        node::end(&mut node);
    }
}

/// Runs `work` on a thread of its own and gives its result when done: the wallet program and the timers block,
/// and the executor's few threads must stay free for the rest, the idle check among them.
fn off<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl Future<Output = T> {
    let (done, result) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    async move { result.await.expect("the work's thread ends by sending") }
}

/// The passphrase as a request's field.
fn pass(passphrase: &Secret) -> (&'static str, wallet::Value<'_>) {
    ("passphrase", wallet::Value::Text(&passphrase.0))
}

/// Whether `message` comes by itself, at any moment: what went wrong stays on the screen through it, or a person might
/// never see it.
const fn quiet(message: &Message) -> bool {
    matches!(
        message,
        Message::Tick
            | Message::Watch
            | Message::Idle
            | Message::Ended
            | Message::Renewed
            | Message::Price(_)
            | Message::Calls(_)
            | Message::Sized(_)
            | Message::Event(..)
    )
}

/// A message with the service's next event. It holds the events alone, so a service the app lets go ends.
fn listen(service: &Service) -> Task<Message> {
    let (run, events) = (service.run, service.events());
    Task::perform(off(move || wallet::event(&events)), move |event| Message::Event(run, event))
}

/// Opens the page the app's releases are on in the person's own browser: always this address, none that was told, by
/// the system's own program, on Windows at its place.
fn download() {
    let mut opener = if cfg!(windows) {
        let Some(root) = std::env::var_os("SystemRoot") else { return };
        let mut handler = std::process::Command::new(std::path::Path::new(&root).join("System32").join("rundll32.exe"));
        handler.arg("url.dll,FileProtocolHandler");
        handler
    } else {
        std::process::Command::new("xdg-open")
    };
    let _ = opener.arg("https://null0z.org/downloads").spawn();
}

/// The window's close button, heard whatever the app shows.
fn closes(_: &App) -> iced::Subscription<Message> {
    iced::window::close_requests().map(Message::Close)
}

/// A message to see, in a minute, whether the wallet has sat idle long enough to lock.
fn idle() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(60))), |()| Message::Idle)
}

/// A message to read the node's log again, in five seconds.
fn watch() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(5))), |()| Message::Watch)
}

/// A message a second from now, to count the seconds a payment is proving.
fn second() -> Task<Message> {
    Task::perform(off(move || std::thread::sleep(std::time::Duration::from_secs(1))), |()| Message::Tick)
}

/// Seconds as minutes and seconds, `0:07`.
fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A labelled line of a payment's card: the label on the left, the value on the right.
fn line<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    let value = text(value).width(Length::Fill).align_x(Alignment::End);
    row![cap(label), value].spacing(24).align_y(Alignment::Center).into()
}

/// A wait of `seconds` in the coming minutes or hours, as "in about".
fn soon(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60).max(1);
    match minutes {
        ..120 => said("wait.minutes", &[("n", &minutes.to_string())]),
        _ => said("wait.hours", &[("n", &minutes.div_ceil(60).to_string())]),
    }
}

/// The icon of a payment's kind: an arrow in or out, a shield into the private balance, a globe into the public one.
fn drawn(entry: &wallet::Entry) -> &'static str {
    match entry.kind {
        "activity.kind.shielded" | "activity.kind.moved" => "shield",
        "activity.kind.unshielded" => "globe",
        _ if entry.came => "down",
        _ => "up",
    }
}

/// Whether nothing more comes of a payment: a block holds it, or its cancel.
fn over(entry: &wallet::Entry) -> bool {
    entry.mined || entry.cancel == Cancel::Done
}

/// How a payment stands: in a block, being cancelled or cancelled, confirmed by the relays and waiting for a block, or
/// waiting.
fn stands(entry: &wallet::Entry) -> &'static str {
    word(match entry.relays {
        _ if entry.mined => "activity.state.mined",
        _ if entry.cancel == Cancel::Waits => "activity.state.cancelling",
        _ if entry.cancel == Cancel::Done => "activity.state.cancelled",
        Some(relays) if relays.confirmed => "activity.state.confirmed",
        _ => "activity.state.waiting",
    })
}

/// `Confirmed by 3 of 4 relays`, never final, which only a block is; and until the wallet calls the payment confirmed,
/// `Signed by 1 of 4 relays`.
fn told(relays: wallet::Relays) -> String {
    let name = if relays.confirmed { "activity.relays" } else { "activity.relays.signed" };
    said(name, &[("n", &relays.signed.to_string()), ("all", &relays.of.to_string())])
}

/// A label: small capitals in the mono font, quiet.
fn cap<'a>(name: &'static str) -> iced::widget::Text<'a> {
    text(word(name).to_uppercase()).font(style::MONO).size(11).color(style::now().dim)
}

/// A count with its thousands apart, `48,112`.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let parts: Vec<&str> =
        digits.as_bytes().rchunks(3).rev().map(|part| std::str::from_utf8(part).unwrap_or("")).collect();
    parts.join(",")
}

/// What a payment's line says under its kind. An address or a memo's long word breaks where the column ends, or it would
/// lie over the next.
fn beneath<'a>(said: String) -> Element<'a, Message> {
    text(said).size(13).color(style::now().dim).wrapping(text::Wrapping::WordOrGlyph).into()
}

/// An address cut to its ends, for a card.
fn short(address: &str) -> String {
    let chars: Vec<char> = address.chars().collect();
    if chars.len() <= 20 {
        return address.to_owned();
    }
    format!("{}...{}", chars[..10].iter().collect::<String>(), chars[chars.len() - 6..].iter().collect::<String>())
}

/// The coin's mark: its name in the mono font, `0z` in green.
fn mark<'a>() -> Element<'a, Message> {
    // The mono face at its one weight: Windows' is a variable font, of which only the regular is found.
    let name = move |part: &'static str| text(word(part)).font(style::MONO).size(19);
    row![
        icon::mark(22.0),
        space().width(9),
        name("mark.null").color(style::now().ink),
        name("mark.0z").color(style::now().green)
    ]
    .align_y(Alignment::Center)
    .into()
}

/// A choice card on the first screen: its title and what it means, white-edged when chosen.
fn choice<'a>(chosen: bool, new: bool, title: &'static str, line: &'static str) -> Element<'a, Message> {
    let shown = column![
        text(word(title)).font(style::BOLD).color(style::now().head),
        text(word(line)).size(14).color(style::now().muted)
    ];
    // A thin ring, with the accent's dot in it for the way chosen.
    let dot = container(space()).width(8).height(8).style(style::fill(if chosen {
        style::now().green
    } else {
        style::now().card
    }));
    let ring = container(dot).style(style::radio(chosen)).center_x(18).center_y(18);
    button(row![ring, shown.spacing(2)].spacing(14).align_y(Alignment::Center))
        .style(style::choice(chosen))
        .padding([16, 20])
        .width(Length::Fill)
        .on_press(Message::Chosen(new))
        .into()
}

/// A labelled field, hidden as typed if `secret`, whose Enter goes on.
fn entry<'a>(label: &str, at: usize, value: &Secret, secret: bool) -> Element<'a, Message> {
    labelled(label, value, move |typed| Message::Typed(at, typed), Message::Next, |field| field.secure(secret))
}

/// A labelled field: what typing in it says, what Enter does, and what `made` makes of it beside.
fn labelled<'a>(
    label: &str,
    value: &Secret,
    typed: impl Fn(Secret) -> Message + 'a,
    enter: Message,
    made: impl FnOnce(iced::widget::TextInput<'a, Message>) -> iced::widget::TextInput<'a, Message>,
) -> Element<'a, Message> {
    let field = text_input("", &value.0).on_input(move |text| typed(Secret(text))).on_submit(enter);
    column![
        text(label.to_uppercase()).font(style::MONO).size(11).color(style::now().dim),
        made(field).style(style::field).padding([10, 14]),
    ]
    .spacing(8)
    .into()
}

/// Whether `word` is one of the words a wallet uses.
fn known(word: &str) -> bool {
    BIP39.lines().any(|listed| listed == word)
}

/// A ? that shows the entry `key` while the pointer is on it: what a screen need not say to everyone.
fn asked<'a>(key: &'static str) -> Element<'a, Message> {
    let told = container(text(word(key)).size(13).color(style::now().ink))
        .style(style::dialog)
        .padding([10, 14])
        .max_width(320);
    iced::widget::tooltip(icon("help", 16.0, style::now().dim), told, iced::widget::tooltip::Position::Bottom).into()
}

/// A quiet sentence under a screen's fields.
fn note<'a>(said: &str) -> Element<'a, Message> {
    text(said.to_owned()).size(13).color(style::now().muted).into()
}

impl Drop for App {
    /// However the app ends, what it started ends with it.
    fn drop(&mut self) {
        end(self.service.take(), self.node.0.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app on `screen`, with the values a person would see there.
    pub fn on(screen: Screen) -> App {
        let words = "save caught vehicle fitness daughter cactus change donkey trick special announce sniff rib comfort \
                     trial permit hover lend advance kangaroo convince reward until gravity";
        let public =
            "rnlz1qgjf6pdgdhms0ygxsdscr5pma8s4zsvp2ep4d4u90vp6czlumd0uw8630d9lyzl99u4vs0c5cqg4m2gk7zjk".to_owned();
        App {
            folder: PathBuf::from("data"),
            screen,
            new: true,
            words: Secret(words.to_owned()),
            born: None,
            fields: if matches!(screen, Screen::Send | Screen::Move) {
                let mut fields = vec![Secret::default(); FIELDS];
                (fields[0], fields[1]) = (Secret(public.clone()), Secret("120".to_owned()));
                fields
            } else {
                vec![Secret::default(); FIELDS]
            },
            service: None,
            error: (screen == Screen::Check).then(|| said("first.check.wrong", &[("n", "11")])),
            failure: (screen == Screen::Failed)
                .then(|| Refusal { code: "funds".to_owned(), message: "too little".to_owned() }),
            balances: Some(("442.225".to_owned(), "150".to_owned())),
            public_ready: 15_000_000_000,
            private_ready: 44_222_500_000,
            moves: (u64::from(screen == Screen::Send) * 3, false),
            mining: (screen == Screen::Home).then(|| ("22.5".to_owned(), 806)),
            older: None,
            fresh: (true, true),
            later: matches!(screen, Screen::Home | Screen::Move)
                .then(|| ("420.175".to_owned(), "22.05".to_owned(), 3_000)),
            own: Some("null0z1q8f3kz7w0x5p2m9t4r6c1v8n3j5h7d2s0a4e6g9u1y3k5b7l".to_owned()),
            addresses: Some((
                "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8".to_owned(),
                public.clone(),
                qr_code::Data::new(&public).ok(),
            )),
            payment: (
                Payment {
                    to: "nlzt0s5b89ef2971143eb0b453cd11abe0e5f37cbfae6fa1ba2e6e85d8".to_owned(),
                    amount: 12_000_000_000,
                    memo: "Thank you for the bikes".to_owned(),
                    public: false,
                    others: Vec::new(),
                },
                7,
            ),
            paid: (screen == Screen::Sent).then_some(2_000),
            priced: None,
            all: None,
            asked: Asked::Private { full: false },
            shielding: true,
            public_pay: (screen == Screen::Send, true),
            amounts: Amounts::Shown,
            from: Screen::Send,
            node: (None, true, node::Seen::default()),
            rates: node::Rates::default(),
            stopping: None,
            ending: 0,
            died: false,
            moved: None,
            touched: std::time::Instant::now(),
            chain: if screen == Screen::Failed { Chain::Unreachable } else { Chain::Read(784) },
            old: false,
            busy: None,
            #[cfg(feature = "public-test-network")]
            remember: (false, false),
            tray: None,
            asking: false,
            kept: settings::Kept { threads: 4, fast: false, public: false, idle: 10 },
            look: look::Look::default(),
            editing: None,
            another: (false, false),
            asides: Vec::new(),
            site: None,
            cancel: None,
            watched: false,
            topic: help::topic(screen),
            before: None,
            revealed: false,
            typing: 7,
            missed: None,
            forgot: false,
            changing: (false, false),
            request: None,
            calls: ["change-passphrase", "restore", "new-address", "request"].map(str::to_owned).into(),
            told: std::time::Instant::now(),
            turned: None,
            size: Some(38_000_000),
            relay: relay::Relay::default(),
            just: None,
            people: Vec::new(),
            items: items::Items::default(),
            rules: rules::Rules::default(),
            arriving: Vec::new(),
            at: 0,
            sent: (String::new(), None),
            activity: (listed(), Shown::All, Some(3)),
        }
    }

    /// Activity's lines as a wallet's service lists them: a payment in, one waiting, a block mined, a payment out.
    fn listed() -> Vec<wallet::Entry> {
        wallet::entries(
            &rpc::parse(
                r#"{"items":[
                {"kind":"received","amount":31000000000,"fee":0,"height":12,"memo":"Rent, December","state":"mined"},
                {"kind":"sent","amount":250000000,"fee":1000,"height":null,"memo":"","state":"waiting","to":"9f2c"},
                {"kind":"mined","amount":2500000000,"fee":0,"height":4,"memo":"","state":"waiting","ripens_at":24},
                {"kind":"sent","amount":12000000000,"fee":1000,"height":31,"memo":"Thank you for the bikes","state":"mined","to":"9f2c"}]}"#,
            )
            .expect("JSON"),
            &["tnlz1home"],
        )
    }

    /// Lines of tokens and NFTs, as the wallet lists them: a transaction's money stands in its first line.
    fn things() -> Vec<wallet::Entry> {
        let maker = "tnlz1q9m2kdw8x0c5v7n3j4h6g2f9d8s7a6p5r4t3y2w1z0q9m8n7b6v5c4x3x7qa";
        let line = |did: &str, id: &str, money: [u64; 4], height: &str, what: &str| {
            let ([amount, got, fee, price], mined) = (money, height != "null");
            let state = if mined { "mined" } else { "waiting" };
            format!(
                r#"{{"kind":"item","did":"{did}","id":"{id}","amount":{amount},"got":{got},"fee":{fee},"price":{price},"memo":"",
                "height":{height},"state":"{state}","cancel":{},"with":null,"issuer":"{maker}","marks":"",{what}}}"#,
                !mined
            )
        };
        let nft = |number: u64| {
            format!(r#""token":null,"object":"82","nft":{{"kind":2,"number":{number},"card":"05","from":""}}"#)
        };
        let token = r#""token":{"name":"NLZ","amount":"240"},"object":null,"nft":null"#;
        let bare = r#""token":null,"object":"01","nft":null"#;
        let lines = [
            line("bought", "a1", [500_000_000, 0, 1_000, 0], "null", &nft(412)),
            line("bought", "a1-1", [0; 4], "null", &nft(97)),
            line("changed", "a2", [1_000_000_000, 0, 1_000, 0], "80", &nft(8)),
            line("sold", "a3", [0, 700_000_000, 0, 700_000_000], "79", &nft(31)),
            line("offered", "a4", [0, 0, 1_000, 700_000_000], "78", &nft(31)),
            line("came", "a5", [0; 4], "77", token),
            line("given", "a6", [0, 0, 1_000, 0], "76", bare),
            line("lent", "a7", [0, 300_000_000, 1_000, 0], "75", &nft(5)),
        ];
        let listed = rpc::parse(&format!(r#"{{"items":[{}]}}"#, lines.join(","))).expect("JSON");
        wallet::entries(&listed, &["tnlz1home"])
    }

    #[test]
    fn a_line_of_a_token_or_an_nft_says_what_became_of_it_whose_it_is_and_what_the_balance_did() {
        let mut app = App::at(std::env::temp_dir().join("null0z-no-such-folder"));
        let (things, whose) = (things(), "tnlz1q9m2k");
        let said: Vec<_> = things.iter().map(|entry| (entry.title(), app.signed(entry))).collect();
        let said: Vec<_> = said.iter().map(|(title, signed)| (title.as_str(), signed.as_str())).collect();
        assert_eq!(
            said,
            [
                ("Bought NFT 412", "\u{2212}5"),
                ("Bought NFT 97", ""),
                ("Changed NFT 8", "\u{2212}10"),
                ("Sold NFT 31", "+7"),
                ("Offered NFT 31", "\u{2212}0.00001"),
                ("Received a token", ""),
                ("Sent an NFT", "\u{2212}0.00001"),
                ("Changed NFT 5", "+3"),
            ],
            "the last is a word of a later wallet"
        );
        let cancel: Vec<_> = things.iter().filter(|entry| entry.cancel == Cancel::Can).collect();
        assert_eq!(cancel, [&things[0]], "a transaction is cancelled by its first line");
        let came: Vec<_> = things.iter().map(|entry| (entry.came, entry.to_public())).collect();
        assert_eq!(
            came,
            [3, 5, 7].iter().fold([(false, false); 8], |mut came, at| {
                came[*at] = (true, true);
                came
            })
        );
        assert!(app.under(&things[0]).starts_with(whose));
        let token = app.under(&things[5]);
        assert!(token.starts_with("240 NLZ \u{b7} ") && token.contains(whose), "a token's name stands with its issuer");
        assert_eq!(app.of_token(&("240".to_owned(), String::new())), "240", "a token with no name to show");
        app.amounts = Amounts::Hidden;
        assert!(!app.under(&things[5]).contains("240") && app.signed(&things[1]).is_empty());
        (app.screen, app.activity) = (Screen::Activity, (things, Shown::All, Some(4)));
        assert!(iced_test::simulator(app.view()).find("7 NLZ").is_err(), "the price asked is hidden with the amounts");
        app.amounts = Amounts::Shown;
        assert!(iced_test::simulator(app.view()).find("7 NLZ").is_ok(), "the price asked, on the line's card");
    }

    /// The app on `screen` over the live folder `NULL0Z_LIVE`, opened with `NULL0Z_PASS` by the wallet's service
    /// once it has read the chain, its balances and addresses as the service reads them.
    fn live(screen: Screen) -> App {
        let mut app = on(screen);
        app.folder = PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let service = Service::start(&app.folder, None).expect("the service");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        service.ask("unlock", &[pass(&passphrase)]).expect("unlocked");
        let events = service.events();
        loop {
            match wallet::event(&events) {
                wallet::Event::Node(Chain::Read(_)) => break,
                wallet::Event::Ended => panic!("the service ended"),
                _ => {}
            }
        }
        app.balance(wallet::balances(&service).expect("balances"));
        let (private, public) = wallet::first(&service).expect("addresses");
        app.own = Some(public.clone());
        app.addresses = Some((private, public, None));
        app.service = Some(Arc::new(service));
        app
    }

    /// Sends what the form holds as the screen's button does, and checks the fee the review showed is the one paid,
    /// as Activity lists it.
    fn sent_live(app: &App) {
        let payment = app.payment().expect("a payment the form allows");
        let service = app.service.as_deref().expect("the service");
        // A test chain has no relays registered: `NULL0Z_DIRECT` sends to its node, as Send it directly does.
        let direct = std::env::var_os("NULL0Z_DIRECT").is_some();
        let priced = wallet::fee(service, &payment.people(), payment.public).expect("priced");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        wallet::pay(service, &passphrase, &payment.people(), payment.public, direct).expect("sent");
        let listed =
            service.ask("activity", &[("from", wallet::Value::Number(0)), ("count", wallet::Value::Number(1))]);
        let paid = listed.expect("activity").get("items").param(0).get("fee").number().expect("the fee paid");
        println!("reviewed {priced}, paid {paid}");
        assert_eq!(priced, paid);
        assert!(paid <= payment.most());
    }

    /// Send, live: 1 NLZ to `NULL0Z_TO` with a memo.
    #[test]
    #[ignore = "needs a running test-network node; NULL0Z_LIVE, NULL0Z_PASS, NULL0Z_TO"]
    fn send_live() {
        let mut app = live(Screen::Send);
        let to = std::env::var("NULL0Z_TO").expect("NULL0Z_TO");
        app.fields = vec![Secret(to), Secret("1".to_owned()), Secret("live".to_owned()), Secret::default()];
        sent_live(&app);
    }

    /// Quit in the middle of a first read of the chain leaves no wallet process behind, within three seconds.
    #[test]
    #[ignore = "needs a running test-network node; NULL0Z_LIVE, NULL0Z_PASS"]
    fn quit_live() {
        let folder = PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let service = Service::start(&folder, None).expect("the service");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        service.ask("unlock", &[pass(&passphrase)]).expect("unlocked");
        let began = std::time::Instant::now();
        service.stop();
        assert!(service.left() && began.elapsed() < std::time::Duration::from_secs(3));
    }

    /// A process that has ended, standing for a program of the app's.
    fn ended() -> std::process::Child {
        let mut this = std::process::Command::new(std::env::current_exe().expect("this test"));
        let mut ended = this.arg("--list").stdout(std::process::Stdio::null()).spawn().expect("started");
        ended.wait().expect("ended");
        ended
    }

    /// A node that ended by itself is not shown as on, and one that is stopping is not started beside.
    #[test]
    fn a_node_that_ended_is_seen() {
        let mut app = on(Screen::Mining);
        app.folder = PathBuf::from("no such folder");
        app.node.0 = Some(ended());
        let _ = app.update(Message::Watch);
        assert!(app.died && !app.runs() && app.screen == Screen::Node);
        app.stopping = Some(After::Off);
        let _ = app.update(Message::Ready(Ok(())));
        assert!(app.node.0.is_none() && app.stopping == Some(After::Off));
        let _ = app.update(Message::Ended);
        assert!(!app.runs());
    }

    /// Send opens on the private balance even while every private note is in a payment not yet mined.
    #[test]
    fn send_opens_on_the_private_balance() {
        let mut app = on(Screen::Home);
        app.private_ready = 0;
        let _ = app.go(Screen::Send);
        assert!(!app.public_pay.0);
    }

    /// A bond refused leaves its dialog open with why; another relay's bond ended closes it and leaves this
    /// computer's node as it was.
    #[test]
    fn a_relay_dialog_says_why_and_ends_another_relays_bond_alone() {
        let mut app = on(Screen::Relay);
        (app.relay, app.folder) = (relay::tests::drawn("relay-turning-on"), relay::tests::folder("relay-turning-on"));
        app.relay.busy = true;
        let _ = app.update(Message::RelayDone(relay::Ask::On, Err(word("locked.wrong").to_owned())));
        assert!(!app.relay.busy && app.relay.asking == Some(relay::Ask::On));
        assert_eq!(app.error.as_deref(), Some(word("locked.wrong")));
        let other = relay::Ask::Off("1f05".to_owned());
        app.relay.asking = Some(other.clone());
        let _ = app.update(Message::RelayDone(other, Ok(())));
        assert!(app.relay.asking.is_none() && app.error.is_none() && app.stopping.is_none());
        assert!(node::relays(&app.folder).is_none());
        std::fs::remove_dir_all(&app.folder).expect("removed");
    }

    /// No relay is turned on while a reach check holds its port; once the check ends, it can be.
    #[test]
    fn a_relay_waits_for_a_reach_check_to_end() {
        let mut app = on(Screen::Relay);
        (app.relay, app.node.0) = (relay::tests::drawn("relay-turning-on"), Some(ended()));
        app.balances = Some(("1442.225".to_owned(), "150".to_owned()));
        assert!(app.turns_on());
        app.relay.checking.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(!app.turns_on());
        app.relay.checking.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        assert!(app.turns_on());
    }

    /// A folder holding a kept passphrase, as a test network's build writes it.
    fn kept(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("null0z-kept-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("passphrase"), "correct horse").expect("written");
        folder
    }

    /// A main network's build never reads a passphrase file, whatever lies in its folder.
    #[test]
    #[cfg(not(feature = "public-test-network"))]
    fn a_main_network_build_never_opens_with_a_kept_passphrase() {
        let mut app = on(Screen::Locked);
        app.folder = kept("main");
        assert_eq!(app.open_kept().units(), 0);
        assert!(app.fields[0].0.is_empty() && app.busy.is_none());
        std::fs::remove_dir_all(&app.folder).expect("removed");
    }

    /// A test network's build opens with the kept passphrase at start; one that no longer opens the wallet is
    /// forgotten and Locked asks as ever, with nothing more said.
    #[test]
    #[cfg(feature = "public-test-network")]
    fn a_kept_passphrase_opens_the_wallet_and_a_stale_one_is_forgotten() {
        let mut app = on(Screen::Locked);
        (app.folder, app.error) = (kept("test"), None);
        assert!(app.open_kept().units() > 0);
        assert!(app.fields[0].0 == "correct horse" && app.remember == (false, true) && app.busy.is_some());
        // A wallet program that did not start keeps it, and says so.
        let _ = app.update(Message::Opened(Err("the wallet program did not start".to_owned())));
        assert!(remember::on(&app.folder) && app.error.as_deref() == Some("the wallet program did not start"));
        assert!(app.open_kept().units() > 0);
        let _ = app.update(Message::Opened(Err(word("locked.wrong").to_owned())));
        assert!(!remember::on(&app.folder) && app.error.is_none() && app.fields[0].0.is_empty());
        assert_eq!(app.open_kept().units(), 0);
        std::fs::remove_dir_all(&app.folder).expect("removed");
    }

    /// A locked wallet's node mines again at start when its address is written, and waits for the wallet when not.
    #[test]
    fn a_miner_resumes_before_the_wallet_is_opened() {
        let folder = std::env::temp_dir().join(format!("null0z-resume-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let mut app = on(Screen::Locked);
        (app.folder, app.service, app.kept.public) = (folder.clone(), None, false);
        std::fs::write(folder.join("run"), "off").expect("written");
        assert_eq!(app.resume().units(), 0);
        std::fs::write(folder.join("run"), "miner").expect("written");
        assert_eq!(app.resume().units(), 0);
        std::fs::write(folder.join("address"), "s").expect("written");
        assert!(app.resume().units() > 0 && app.node.1);
        std::fs::write(folder.join("run"), "node").expect("written");
        std::fs::remove_file(folder.join("address")).expect("removed");
        assert!(app.resume().units() > 0 && !app.node.1);
        std::fs::remove_dir_all(folder).expect("removed");
    }

    /// Quit during a Stop leaves once both have ended, not with the first, and keeps nothing typed meanwhile.
    #[test]
    fn quit_waits_for_all_it_ends() {
        let mut app = on(Screen::Home);
        (app.stopping, app.ending) = (Some(After::Off), 1);
        let _ = app.update(Message::Tray(Some(tray::Asked::Quit)));
        assert!(app.ending == 2 && app.stopping == Some(After::Quit));
        assert!(app.words.0.is_empty() && app.fields.iter().all(|field| field.0.is_empty()));
        let _ = app.update(Message::Ended);
        assert_eq!(app.ending, 1);
        let _ = app.update(Message::Ended);
        assert_eq!(app.ending, 0);
    }

    /// Help opened from Restore and left again shows Restore as it was, its typed words still there.
    #[test]
    fn help_keeps_what_was_typed() {
        let mut app = on(Screen::Restore);
        app.fields[0] = Secret("harbor".to_owned());
        let _ = app.update(Message::Go(Screen::Help));
        let _ = app.update(Message::Topic(3));
        let _ = app.update(Message::Back);
        assert_eq!((app.screen, app.fields[0].0.as_str()), (Screen::Restore, "harbor"));
    }

    /// Move, live: 0.5 NLZ from the private balance to the public one, or with `NULL0Z_SHIELD` 0.25 back.
    #[test]
    #[ignore = "needs a running test-network node; NULL0Z_LIVE, NULL0Z_PASS"]
    fn move_live() {
        let mut app = live(Screen::Move);
        app.shielding = std::env::var_os("NULL0Z_SHIELD").is_some();
        let amount = if app.shielding { "0.25" } else { "0.5" };
        app.fields = vec![Secret::default(), Secret(amount.to_owned()), Secret::default(), Secret::default()];
        sent_live(&app);
    }

    /// The app as it runs, on the folder `NULL0Z_WALK` with the programs beside this test, driven by the steps a
    /// person or a script appends to `NULL0Z_WALK/../steps`, one a line: the emulator's own (`click "Continue"`,
    /// `click (300, 400)`, `type "words"`, `type enter`, `expect "Home"`), or `shot <name>`, the screen to
    /// `<name>-tiny-skia.png`, `paste <file>`, what Paste under Private contracts reads, `pump <seconds>`,
    /// `wait "<text>" <seconds>`, `close` (the window's close button), `tray quit` (Quit on the icon in the notification area, which the app has here as it runs), `new wallet` (on
    /// the first screen: a wallet made and its words typed back, none of them drawn or written) and `quit`. What each
    /// did goes to the log beside them. The window is 720 high, or `NULL0Z_TALL`.
    #[test]
    #[ignore = "drives the real programs: NULL0Z_WALK, with wallet and node beside the test"]
    fn walk() {
        use iced_test::Instruction;
        use iced_test::emulator::{Emulator, Event, Mode};
        use iced_test::futures::futures::channel::mpsc;
        use std::io::Write as _;
        use std::time::{Duration, Instant};

        let folder = PathBuf::from(std::env::var("NULL0Z_WALK").expect("NULL0Z_WALK"));
        let steps = folder.with_file_name("steps");
        let tall: f32 = std::env::var("NULL0Z_TALL").map_or(720.0, |tall| tall.parse().expect("a height"));
        let mut log = std::fs::File::create(steps.with_extension("log")).expect("the log");
        let boot = move || {
            let alone = tray::alone(&folder, None);
            App::boot(folder.clone(), alone.map(|alone| tray::Tray::new(MARK, 64, alone, None)))
        };
        let program =
            iced::application(boot, App::update, App::view).theme(|_: &App| style::theme()).default_font(style::SANS);
        let (sender, mut events) = mpsc::channel(100);
        let mut emulator = Emulator::new(sender, &program, Mode::Immediate, (1040.0, tall).into());
        // Every action the app's tasks make is done; an instruction's own end says whether it found its target.
        let mut pump = |emulator: &mut Emulator<_>, seconds: f64| {
            let (until, mut found) = (Instant::now() + Duration::from_secs_f64(seconds), None);
            while Instant::now() < until {
                match events.try_recv() {
                    Ok(Event::Action(action)) => emulator.perform(&program, action),
                    Ok(Event::Ready) => found = found.or(Some(true)),
                    Ok(Event::Failed(_)) => found = Some(false),
                    _ => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            found
        };
        let mut done = 0;
        loop {
            let all = std::fs::read_to_string(&steps).unwrap_or_default();
            let Some(step) = all.lines().nth(done).map(str::to_owned) else {
                pump(&mut emulator, 0.3);
                continue;
            };
            done += 1;
            let said = if step == "quit" {
                break;
            } else if step == "close" || step == "tray quit" {
                let message = if step == "close" {
                    Message::Close(iced::window::Id::unique())
                } else {
                    Message::Tray(Some(tray::Asked::Quit))
                };
                emulator.update(&program, message);
                pump(&mut emulator, 0.5);
                "done".to_owned()
            } else if step == "new wallet" {
                let (words, born) = wallet::made().expect("words");
                let typed = CHECKED.map(|n| words.0.split_whitespace().nth(n - 1).expect("24 words").to_owned());
                emulator.update(&program, Message::Made(Ok((words, born))));
                emulator.update(&program, Message::Next);
                for (at, typed) in typed.into_iter().enumerate() {
                    emulator.update(&program, Message::Typed(at, Secret(typed)));
                }
                emulator.update(&program, Message::Next);
                pump(&mut emulator, 0.5);
                format!("made, its birthday {born:?}")
            } else if let Some(name) = step.strip_prefix("shot ") {
                // Drawn as the screen test draws, from the emulator's view: its own screenshot spends its cache.
                let settings = settings();
                let mut drawn = iced_test::Simulator::with_size(settings, (1040.0, tall), emulator.view(&program));
                let shot =
                    drawn.snapshot(&style::theme()).and_then(|shot| shot.matches_image(steps.with_file_name(name)));
                format!("{shot:?}")
            } else if let Some(file) = step.strip_prefix("paste ") {
                let text = std::fs::read_to_string(steps.with_file_name(file)).ok();
                emulator.update(&program, Message::Rules(rules::Step::Pasted(text)));
                pump(&mut emulator, 0.5);
                "pasted".to_owned()
            } else if let Some(seconds) = step.strip_prefix("pump ") {
                pump(&mut emulator, seconds.parse().unwrap_or(1.0));
                "pumped".to_owned()
            } else if let Some((text, seconds)) = step.strip_prefix("wait ").and_then(|rest| rest.rsplit_once(' ')) {
                let until = Instant::now() + Duration::from_secs(seconds.parse().unwrap_or(60));
                let expect = Instruction::parse(&format!("expect {text}")).expect("a text");
                loop {
                    emulator.run(&program, expect.clone());
                    if pump(&mut emulator, 0.5) == Some(true) {
                        break "seen".to_owned();
                    }
                    if Instant::now() > until {
                        break "not seen".to_owned();
                    }
                }
            } else {
                match Instruction::parse(&step) {
                    Ok(instruction) => {
                        emulator.run(&program, instruction);
                        match pump(&mut emulator, 0.5) {
                            Some(false) => "not found".to_owned(),
                            _ => "done".to_owned(),
                        }
                    }
                    Err(e) => e.to_string(),
                }
            };
            // The step itself may hold a passphrase: only its number and what it did are written.
            let _ = writeln!(log, "{done} {said}");
        }
        drop(emulator.into_state());
    }

    /// A node's log for the screens drawn: an hour's rates and three blocks.
    fn log_drawn() -> String {
        use std::fmt::Write as _;
        let mut log = String::from(
            "[07:15:02] chain  height 781, difficulty 36 (about 43200 s a block alone), 0 tx waiting, 8 peers\n[07:20:00] block  found block 781, waiting\n",
        );
        for at in 0..60u64 {
            let rate = if at == 30 { 150 } else { 350 + at % 7 * 5 };
            let _ = writeln!(
                log,
                "[07:{at:02}:00] miner  speed 10s/60s/15m 370 {rate} 360 H/s, max 400 H/s, 2 blocks found"
            );
        }
        log += "[08:14:00] chain  height 784, difficulty 36 (about 43200 s a block alone), 0 tx waiting, 8 peers\n";
        log
    }

    #[test]
    fn a_payment_just_sent_is_listed_once() {
        let mut app = on(Screen::Sending);
        app.paid(Ok("ab".to_owned()));
        let sent = |app: &App| {
            app.activity.0.iter().filter(|entry| entry.amount == 12_000_000_000).map(|entry| entry.block).collect()
        };
        let listed: Vec<Option<u64>> = sent(&app);
        assert_eq!(listed, [None, Some(31)]);
        // A list from before the payment keeps it; one that has it takes its place.
        let old = app.activity.0.split_off(1);
        app.list(old.clone());
        assert_eq!(sent(&app), listed);
        let mined = wallet::Entry { block: Some(784), mined: true, ..app.activity.0[0].clone() };
        app.list([vec![mined], old.clone()].concat());
        assert_eq!(sent(&app), [Some(784), Some(31)]);
        // Read past the height it was sent at, the wallet's own list is all.
        app.paid(Ok("ab".to_owned()));
        let _ = app.told(wallet::Event::Node(Chain::Read(785)));
        app.list(old);
        assert_eq!(sent(&app), [Some(31)]);
    }

    #[test]
    fn an_update_is_asked_for_while_the_wallet_says_so() {
        let mut app = on(Screen::Home);
        for needed in [true, false] {
            let _ = app.told(wallet::Event::Update(needed));
            assert_eq!(app.old, needed);
        }
    }

    #[test]
    fn a_payment_sent_after_the_wallet_locked_opens_nothing() {
        let mut app = on(Screen::Sending);
        let (entries, sent) = (app.activity.0.clone(), app.payment.0.clone());
        let _ = app.update(Message::Lock);
        for late in [
            Message::Paid(sent.clone(), Ok("ab".to_owned())),
            Message::Listed(entries, true),
            Message::Own("rnlz1".to_owned()),
        ] {
            let _ = app.update(late);
            assert!(app.screen == Screen::Locked && app.activity.0.is_empty() && app.just.is_none());
            assert!(app.own.is_none() && app.payment.0 == Payment::default());
        }
        // Nor once it is open again.
        app.screen = Screen::Home;
        let _ = app.update(Message::Paid(sent, Ok("ab".to_owned())));
        assert!(app.screen == Screen::Home && app.just.is_none());
    }

    #[test]
    fn nothing_is_called_up_to_date_before_the_wallet_has_read() {
        let mut app = on(Screen::Home);
        let balances = |reading| wallet::Balances {
            private: "1".to_owned(),
            private_ready: 100_000_000,
            public: "0".to_owned(),
            public_ready: 0,
            moves: 0,
            mining: None,
            older: None,
            later: None,
            pays_public: true,
            reading,
        };
        let entries = app.activity.0.clone();
        let _ = app.update(Message::Lock);
        app.screen = Screen::Home;
        app.chain = Chain::Read(784);
        // What the wallet kept from its last time is shown, and not called up to date.
        let _ = app.update(Message::Balance(balances(true)));
        let _ = app.update(Message::Listed(entries.clone(), false));
        assert!(app.balances.is_some() && !app.read());
        let _ = app.update(Message::Balance(balances(false)));
        assert!(!app.read());
        let _ = app.update(Message::Listed(entries, true));
        assert!(app.read());
        let _ = app.update(Message::Lock);
        assert!(!app.read());
    }

    #[test]
    fn only_words_made_here_have_a_birthday() {
        let mut app = on(Screen::Setup);
        let words = vec!["abandon"; 24].join(" ");
        let _ = app.update(Message::Made(Ok((Secret(words), Some(2_472)))));
        assert!(app.screen == Screen::Words && app.born == Some(2_472));
        // Made again after going back, they are as new.
        let _ = app.update(Message::Back);
        let _ = app.update(Message::Made(Ok((Secret("harbor velvet".to_owned()), Some(2_472)))));
        assert!(app.words.0 == "harbor velvet" && app.born == Some(2_472));
        // Back, and words typed in instead: they may have been paid before.
        let _ = app.update(Message::Back);
        let _ = app.update(Message::Chosen(false));
        let _ = app.update(Message::Next);
        assert_eq!(app.screen, Screen::Restore);
        let late = || Message::Made(Ok((Secret("harbor velvet".to_owned()), Some(2_472))));
        let _ = app.restoring(&vec![Secret("abandon".to_owned()); 24]);
        let typed = app.words.0.clone();
        assert!(app.born.is_none() && !typed.is_empty());
        // Words asked for before that and made only now are not taken, on that screen or the next.
        let _ = app.update(late());
        assert!(app.screen == Screen::Restore && app.words.0 == typed && app.born.is_none());
        // And on to the passphrase with them.
        let _ = app.update(Message::Done(Ok(())));
        let _ = app.update(late());
        assert!(app.screen == Screen::Passphrase && app.words.0 == typed && app.born.is_none());
        // Closed before the passphrase, the app keeps neither.
        let app = App::at(std::env::temp_dir().join("null0z-none"));
        assert!(app.words.0.is_empty() && app.born.is_none());
    }

    /// A wallet that does not take the newest blocks says so on Home, also while an update is needed.
    #[test]
    fn a_wallet_too_old_for_the_newest_blocks_says_so() {
        for (chain, old, state, note) in [
            (Chain::TooOld, false, "state.too_old", "home.too_old"),
            (Chain::TooOld, true, "state.too_old", "home.too_old"),
            (Chain::Outdated, true, "state.outdated", "home.outdated"),
        ] {
            let mut app = on(Screen::Home);
            (app.chain, app.old) = (chain, old);
            let mut drawn = iced_test::Simulator::with_size(settings(), (1040.0, 664.0), app.view());
            assert!(drawn.find(word(state)).is_ok() && drawn.find(word(note)).is_ok());
            assert!(drawn.find(word("state.up_to_date")).is_err());
        }
    }

    #[test]
    fn a_wallet_still_reading_says_how_far_it_is() {
        let mut app = on(Screen::Home);
        let mut says = |chain| {
            app.chain = chain;
            app.reading("home.stale")
        };
        let (stale, none) = (word("home.stale"), says(Chain::Reading(None, None)));
        assert_eq!(none, stale);
        assert_eq!(says(Chain::Reading(Some(1_650), Some(2_760))), format!("{stale} Read to block 1,650 of 2,760."));
        // A wallet that does not say where the chain ends, and one read past the end it was told.
        assert_eq!(says(Chain::Reading(Some(1_650), None)), format!("{stale} Read to block 1,650."));
        assert!(says(Chain::Reading(Some(2_761), Some(2_760))).ends_with("2,761 of 2,761."));
    }

    /// Two public payments arriving, one the relays confirmed and one a single relay has signed, and one sent.
    fn arriving() -> Vec<wallet::Entry> {
        let entry = |amount, signed, confirmed, came| wallet::Entry {
            id: if came { "cd" } else { "ab" }.to_owned(),
            kind: if came { "activity.kind.received" } else { "activity.kind.sent_public" },
            thing: None,
            amount,
            came,
            block: None,
            mined: false,
            memo: String::new(),
            relays: Some(wallet::Relays { signed, of: 4, confirmed }),
            cancel: Cancel::No,
        };
        vec![
            entry(50_000_000, 3, true, true),
            entry(1_200_000_000, 1, false, true),
            entry(12_000_000_000, 3, true, false),
        ]
    }

    #[test]
    fn a_payment_arriving_is_shown_while_the_wallet_is_open() {
        let mut app = on(Screen::Home);
        let told = || wallet::Event::Arriving(arriving());
        let _ = app.told(told());
        let first = app.lines().next().expect("a line");
        assert_eq!((app.under(first).as_str(), stands(first)), ("Confirmed by 3 of 4 relays", "Confirmed"));
        let waiting = &app.arriving[1];
        assert_eq!((app.under(waiting).as_str(), stands(waiting)), ("Signed by 1 of 4 relays", "Waiting"));
        // The same list again changes nothing; one that leaves it is gone.
        app.activity.2 = Some(1);
        let _ = app.told(told());
        assert_eq!(app.activity.2, Some(1));
        let _ = app.told(wallet::Event::Arriving(vec![]));
        assert_eq!(app.arriving, []);
        // Nothing arrives on the lock screen, or stays behind it.
        let _ = app.told(told());
        let _ = app.update(Message::Lock);
        assert_eq!(app.arriving, []);
        let _ = app.told(told());
        assert_eq!(app.arriving, []);
    }

    #[test]
    fn a_payment_that_may_have_left_is_not_offered_again() {
        let refused = |code: &str| {
            let mut app = on(Screen::Sending);
            app.paid(Err(Refusal { code: code.to_owned(), message: String::new() }));
            app.standing().1
        };
        let nothing = "Nothing left your wallet";
        for code in ["unread", "relays", "funds", "moving", "address", "amount", "memo", "processor"] {
            assert!(refused(code).contains(nothing), "{code}");
        }
        for code in ["node", "waits", "call", "ended", "new"] {
            assert!(!refused(code).contains(nothing), "{code}");
        }
        // Sent straight to the node only where there are no relays, not where they took nothing just now.
        for (message, direct) in [
            ("relays: fewer than three registered relays answered", true),
            ("relays: no first relay offered the payment took it, so it was not sent", false),
        ] {
            let mut app = on(Screen::Failed);
            app.failure = Some(Refusal { code: "relays".to_owned(), message: message.to_owned() });
            assert!(app.standing().1.contains(nothing));
            let mut drawn = iced_test::simulator(app.view());
            assert_eq!(drawn.find(word("failed.direct")).is_ok(), direct, "{message}");
            assert_eq!(drawn.find(word("failed.busy.lead")).is_ok(), !direct, "{message}");
            assert!(drawn.find(word("failed.again")).is_ok() && drawn.find(message).is_err());
        }
        // Waiting, it has no button that sends it again, though a passphrase is typed.
        let mut app = on(Screen::Failed);
        for (code, sends) in [("waits", false), ("node", true)] {
            app.failure = Some(Refusal { code: code.to_owned(), message: String::new() });
            app.fields[3] = Secret("typed".to_owned());
            let mut drawn = iced_test::simulator(app.view());
            assert_eq!(drawn.find(word("failed.again")).is_ok(), sends, "{code}");
            assert_eq!(drawn.find(word("failed.change")).is_ok(), sends, "{code}");
            assert_eq!(drawn.find(word("waits.activity")).is_ok(), !sends, "{code}");
        }
    }

    #[test]
    fn a_wallet_that_ends_while_it_pays_sends_the_person_to_activity() {
        for (screen, warns) in [(Screen::Sending, true), (Screen::Home, false)] {
            let mut app = on(screen);
            let _ = app.told(wallet::Event::Ended);
            let said = app.error.as_deref().expect("a line on the lock screen");
            assert!(app.screen == Screen::Locked && said.contains("Look in Activity") == warns, "{said}");
        }
    }

    #[test]
    fn a_payment_shows_the_step_it_is_at() {
        let mut app = on(Screen::Sending);
        assert_eq!(app.at, 0, "getting ready until the wallet says more");
        for at in [1, 2] {
            let _ = app.told(wallet::Event::Step(at));
            assert_eq!(app.at, at);
            // The time the proof takes goes once it is made.
            let wait = word(App::made(&app.payment.0).1);
            assert_eq!(iced_test::simulator(app.view()).find(wait).is_ok(), at == 1);
        }
        app.paid(Err(Refusal { code: "relays".to_owned(), message: String::new() }));
        assert!(app.screen == Screen::Failed && app.at == 2, "refused in the step it had reached");
    }

    #[test]
    fn a_payment_sent_shows_the_relays_word_and_keeps_it() {
        let mut app = on(Screen::Sending);
        app.paid(Ok("ab".to_owned()));
        assert!(app.screen == Screen::Sent && app.sent.1.is_none());
        let _ = app.told(wallet::Event::Arriving(arriving()));
        assert!(app.sent.1.is_some_and(|relays| relays.confirmed && relays.signed == 3));
        // Its own line is Activity's, not one arriving; and once a block holds it the word stays.
        assert!(app.lines().all(|entry| entry.id != "ab"));
        let _ = app.told(wallet::Event::Arriving(vec![]));
        assert!(app.sent.1.is_some());
        // Mined, the wallet lists it and the word stays; spent otherwise, it lists it no more and the word goes.
        let mined = wallet::Entry { relays: None, block: Some(785), mined: true, ..arriving().remove(2) };
        app.list(vec![mined]);
        assert!(app.sent.1.is_some());
        app.list(vec![]);
        assert!(app.sent.1.is_none());
        // Another payment's word is not this one's.
        app.paid(Ok("ef".to_owned()));
        let _ = app.told(wallet::Event::Arriving(arriving()));
        assert!(app.sent.1.is_none());
    }

    #[test]
    fn public_coins_in_a_waiting_payment_are_not_offered() {
        let mut app = on(Screen::Move);
        (app.shielding, app.public_ready) = (true, 4_000_000_000);
        app.fields[1] = Secret("39".to_owned());
        assert!(app.short().is_none() && app.payment().is_some());
        // In the balance, but not free until the payment before it is mined.
        app.fields[1] = Secret("120".to_owned());
        assert_eq!(app.short().as_deref(), Some(word("send.error.waiting")));
        assert!(app.payment().is_none());
        // More than the balance has.
        app.fields[1] = Secret("151".to_owned());
        assert!(app.short().is_some_and(|said| said.contains("150 NLZ in your public balance")));
        app.all(0, false);
        assert_eq!(app.fields[1].0, "40");
    }

    /// A passphrase with a letter beyond ASCII is refused here, with why, before the wallet is asked.
    #[test]
    fn a_passphrase_is_typed_on_an_english_keyboard() {
        let mut app = on(Screen::Passphrase);
        app.fields[0] = Secret("smörgåsbord".to_owned());
        app.fields[1] = app.fields[0].clone();
        let _ = app.update(Message::Next);
        assert!(app.busy.is_none() && app.error.as_deref() == Some(word("first.pass.keyboard")));
    }

    /// Another wallet is asked for from Settings, the wallet open: the lock neither offers nor opens it.
    #[test]
    fn the_lock_sets_no_wallet_aside() {
        let mut app = on(Screen::Locked);
        app.calls.push("aside".to_owned());
        assert!(iced_test::simulator(app.view()).find(word("other.title")).is_err());
        // A wallet locked keeps its service, so the lock is told by the screen.
        let _ = app.update(Message::Another(true));
        assert!(!app.another.0);
        app.screen = Screen::Settings;
        let _ = app.update(Message::Another(true));
        assert!(app.another.0);
    }

    #[test]
    fn words_checked_after_going_back_open_nothing() {
        let mut app = on(Screen::Locked);
        let _ = app.update(Message::Forgot);
        assert!(app.screen == Screen::Restore && app.forgot);
        app.words = Secret("harbor velvet".to_owned());
        let _ = app.update(Message::Back);
        let _ = app.update(Message::Done(Ok(())));
        assert!(app.screen == Screen::Locked && app.words.0.is_empty());
        // Refused, they say nothing on the lock screen and leave the passphrase typed there, and Open works again.
        app.busy = Some(Screen::Restore);
        app.fields[0] = Secret("typed".to_owned());
        let _ = app.update(Message::Done(Err("not these words".to_owned())));
        assert!(app.error.is_none() && app.busy.is_none() && app.fields[0].0 == "typed");
        // Nor do they answer for the words typed next.
        let _ = app.update(Message::Forgot);
        let _ = app.update(Message::Done(Ok(())));
        let _ = app.update(Message::Done(Err("not these words".to_owned())));
        assert!(app.screen == Screen::Restore && app.error.is_none());
        // A passphrase refused after "Forgot it?" is not said of the words; on its own screen it is.
        for (asked, said) in [(Screen::Locked, false), (Screen::Restore, true)] {
            app.busy = Some(asked);
            let _ = app.update(Message::Opened(Err("not this passphrase".to_owned())));
            assert_eq!(app.error.is_some(), said);
        }
    }

    #[test]
    fn what_went_wrong_stays_until_the_person_acts() {
        let mut app = on(Screen::Restore);
        app.error = Some("not these words".to_owned());
        let step = Message::Event(0, wallet::Event::Step(1));
        for message in [Message::Renewed, Message::Watch, Message::Tick, Message::Idle, step] {
            let _ = app.update(message);
            assert!(app.error.is_some());
        }
        // An answer from before the wallet locked is as quiet.
        let _ = app.update(Message::Listed(Vec::new(), true));
        assert!(app.error.is_some());
        let _ = app.update(Message::Typed(0, Secret("harbor".to_owned())));
        assert!(app.error.is_none());
    }

    /// The app on `screen` as the picture `name` shows it.
    fn posed(screen: Screen, name: &str) -> App {
        let mut app = rules::tests::drawn(
            name,
            items::tests::drawn(name, people::tests::drawn(name, cancel::tests::drawn(name, on(screen)))),
        );
        if name == "failed-no-relays" {
            app.failure = Some(Refusal { code: "relays".to_owned(), message: "relays: fewer than three".to_owned() });
        }
        if name == "failed-waits" {
            app.failure = Some(Refusal { code: "waits".to_owned(), message: String::new() });
        }
        if screen == Screen::Relay {
            (app.relay, app.folder) = (relay::tests::drawn(name), relay::tests::folder(name));
            app.balances = Some(("1442.225".to_owned(), "150".to_owned()));
            app.calls.extend(relay::CALLS.map(str::to_owned));
        }
        let relayed = screen == Screen::Relay && name != "relay-unready";
        if matches!(name, "node" | "node-starting" | "mining" | "mining-off") || relayed {
            // No node is started: a process that has ended stands for one, and the log is the test's, or still empty.
            app.node.0 = Some(ended());
            app.node.2 = if name == "node-starting" { node::Seen::default() } else { node::seen(&log_drawn()) };
            app.node.1 = name != "mining-off";
        }
        app.died = name == "run-died";
        app.at = match name {
            "sending-ready" => 0,
            "failed-waits" => 2,
            _ => 1,
        };
        match name {
            "home-stale" | "activity-stale" => app.fresh = (false, false),
            "activity-unread" => (app.fresh, app.activity.0) = ((false, false), Vec::new()),
            "activity-things" | "home-things" => (app.activity.0, app.activity.2) = (things(), Some(5)),
            "activity-private" => (app.activity.0, app.activity.2) = (wallet::tests::in_private(), Some(0)),
            "move-waiting" => (app.shielding, app.public_ready) = (true, 4_000_000_000),
            _ => {}
        }
        if name.ends_with("-arriving") {
            app.arriving = arriving();
            app.activity.2 = Some(0);
            app.sent.1 = app.arriving[2].relays;
        }
        app.stopping = match name {
            "node-stopping" | "settings-stopping" => Some(After::Off),
            "quitting" => Some(After::Quit),
            _ => None,
        };
        app.asking = name == "run-asking";
        if name == "settings-changing" {
            app.changing = (true, false);
        }
        if name == "home-card" {
            // A pale card with the small mark, and a plain one, the second's dialog open.
            (app.look.cards, app.editing) = ([(1, 1), (9, 0)], Some(1));
        }
        if name == "receive-asked" {
            let request = "nlz:t1q9x0example?amount=12.5".to_owned();
            (app.asked, app.fields[0]) = (Asked::Public, Secret("12.5".to_owned()));
            app.request = Some((request.clone(), qr_code::Data::new(&request).ok()));
        }
        if name == "help-first" {
            (app.before, app.topic) = (Some(Screen::Setup), 0);
        }
        if name == "restore-wrong" {
            for (field, word) in
                app.fields.iter_mut().zip("harbor velvet anchor maple lamp orbit pebbel qua".split(' '))
            {
                *field = Secret(word.to_owned());
            }
            app.error = Some(said("first.restore.wrong", &[("n", "7")]));
        }
        if name == "home-long" {
            app.balances = Some(("89.8958675".to_owned(), "13770.45123456".to_owned()));
        }
        if name == "home-reading" {
            (app.balances, app.mining, app.chain) = (None, None, Chain::Reading(Some(708), Some(2_760)));
            app.later = None;
            app.activity.0.clear();
        }
        if name == "home-new" {
            (app.balances, app.mining) = (Some(("0".to_owned(), "0".to_owned())), None);
            app.later = None;
            (app.chain, app.fresh) = (Chain::Reading(Some(1_650), Some(2_760)), (false, false));
            app.activity.0.clear();
        }
        if name.ends_with("-another") {
            app.another.0 = true;
            app.calls.push("aside".to_owned());
        }
        if name.contains("-site-") {
            app.site = Some(site::tests::drawn(name));
        }
        if name == "setup-asides" {
            app.asides =
                vec![("aside-1797580800".to_owned(), 1_797_580_800), ("aside-1795000000".to_owned(), 1_795_000_000)];
        }
        if name.ends_with("-renewing") {
            (app.moves, app.older) = ((2, true), Some("22.05".to_owned()));
        }
        if name == "send-passphrase-wrong" {
            app.failure = Some(Refusal { code: "passphrase".to_owned(), message: String::new() });
        }
        app
    }

    /// The app as `posed`; with `-update` after the name while an update is needed, with `-full-update` with every entry
    /// of the side list and a node running too.
    fn pictured(screen: Screen, name: &str) -> App {
        let Some(posed_as) = name.strip_suffix("-update") else { return posed(screen, name) };
        let full = posed_as.strip_suffix("-full");
        let mut app = posed(screen, full.unwrap_or(posed_as));
        app.old = true;
        if full.is_some() {
            app.calls.extend(["items", "rule-list"].into_iter().chain(relay::CALLS).map(str::to_owned));
            (app.node.0, app.node.2) = (Some(ended()), node::seen(&log_drawn()));
        }
        app
    }

    /// An update needed is said, and its button pressed, in the lowest window too, however long the side list is.
    #[test]
    fn an_update_needed_shows_in_the_lowest_window() {
        for name in ["home-update", "home-full-update"] {
            let app = pictured(Screen::Home, name);
            let mut drawn = iced_test::Simulator::with_size(settings(), (1040.0, 664.0), app.view());
            assert!(drawn.find(word("state.up_to_date")).is_err(), "{name}: up to date beside an update needed");
            for line in ["state.network.test", "update.needed"] {
                // A whole line of text is 16.9 high.
                let seen = drawn.click(word(line)).expect("in sight").visible_bounds();
                assert!(seen.is_some_and(|seen| seen.height > 16.0), "{name}, {line}: {seen:?}");
            }
            assert_eq!(drawn.into_messages().filter(|message| matches!(message, Message::Download)).count(), 1);
        }
    }

    /// What a site asks, over the page it came to.
    const SITES: [(Screen, &str); 9] = [
        (Screen::Home, "home-site-login"),
        (Screen::Home, "home-site-login-new"),
        (Screen::Locked, "locked-site-login-wrong"),
        (Screen::Home, "home-site-login-long"),
        (Screen::Home, "home-site-login-sending"),
        (Screen::Home, "home-site-login-answered"),
        (Screen::Home, "home-site-action"),
        (Screen::Home, "home-site-action-token"),
        (Screen::Home, "home-site-action-token-unsent"),
    ];

    /// The screens drawn in the light theme too.
    const LIGHT: [(Screen, &str); 13] = [
        (Screen::Locked, "locked"),
        (Screen::Home, "home"),
        (Screen::Home, "home-card"),
        (Screen::Receive, "receive-asked"),
        (Screen::Send, "send"),
        (Screen::Activity, "activity"),
        (Screen::Settings, "settings"),
        (Screen::Settings, "settings-changing"),
        (Screen::Settings, "settings-another"),
        (Screen::Setup, "setup-asides"),
        (Screen::Home, "home-site-login"),
        (Screen::Home, "home-update"),
        (Screen::Home, "home-full-update"),
    ];

    /// Draws each screen, headless, to `target/screens/<screen>-<renderer>.png`, for a person to look at.
    #[test]
    fn every_screen_draws() {
        let screens = [
            (Screen::Setup, "setup"),
            (Screen::Words, "words"),
            (Screen::Check, "check"),
            (Screen::Restore, "restore"),
            (Screen::Passphrase, "passphrase"),
            (Screen::Locked, "locked"),
            (Screen::Home, "home"),
            (Screen::Home, "home-reading"),
            (Screen::Home, "home-long"),
            (Screen::Home, "home-new"),
            (Screen::Home, "home-stale"),
            (Screen::Home, "home-arriving"),
            (Screen::Home, "home-card"),
            (Screen::Settings, "settings-another"),
            (Screen::Locked, "locked-another"),
            (Screen::Setup, "setup-asides"),
            (Screen::Sent, "sent-arriving"),
            (Screen::Receive, "receive-arriving"),
            (Screen::Activity, "activity-arriving"),
            (Screen::Activity, "activity-stale"),
            (Screen::Activity, "activity-things"),
            (Screen::Activity, "activity-private"),
            (Screen::Home, "home-things"),
            (Screen::Home, "home-update"),
            (Screen::Home, "home-full-update"),
            (Screen::Items, "items-picture-update"),
            (Screen::Activity, "activity-unread"),
            (Screen::Receive, "receive"),
            (Screen::Send, "send"),
            (Screen::Sending, "sending"),
            (Screen::Sending, "sending-ready"),
            (Screen::Sent, "sent"),
            (Screen::Failed, "failed"),
            (Screen::Move, "move"),
            (Screen::Activity, "activity"),
            (Screen::Node, "run"),
            (Screen::Failed, "failed-no-relays"),
            (Screen::Failed, "failed-waits"),
            (Screen::Node, "node"),
            (Screen::Node, "node-starting"),
            (Screen::Node, "run-asking"),
            (Screen::Node, "run-died"),
            (Screen::Node, "node-stopping"),
            (Screen::Settings, "settings-stopping"),
            (Screen::Home, "quitting"),
            (Screen::Mining, "mining"),
            (Screen::Mining, "mining-off"),
            (Screen::Settings, "settings"),
            (Screen::Settings, "settings-changing"),
            (Screen::Receive, "receive-asked"),
            (Screen::Help, "help"),
            (Screen::Help, "help-first"),
            (Screen::Restore, "restore-wrong"),
            (Screen::Send, "send-passphrase-wrong"),
            (Screen::Move, "move-renewing"),
            (Screen::Move, "move-waiting"),
            (Screen::Home, "home-renewing"),
            (Screen::Relay, "relay"),
            (Screen::Relay, "relay-unready"),
            (Screen::Relay, "relay-turning-on"),
            (Screen::Relay, "relay-on"),
            (Screen::Relay, "relay-on-details"),
            (Screen::Relay, "relay-unreached"),
            (Screen::Relay, "relay-turning-off"),
            (Screen::Relay, "relay-ending"),
            (Screen::Relay, "relay-elsewhere"),
        ];
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("screens");
        let _ = std::fs::remove_dir_all(&folder);
        for (screen, name) in screens
            .into_iter()
            .chain(SITES)
            .chain(cancel::tests::SCREENS)
            .chain(people::tests::SCREENS)
            .chain(items::tests::SCREENS)
            .chain(rules::tests::SCREENS)
        {
            let app = pictured(screen, name);
            let settings = settings();
            let mut drawn = iced_test::Simulator::with_size(settings, (1280.0, 800.0), app.view());
            let snapshot = drawn.snapshot(&style::theme()).expect("a snapshot");
            assert!(snapshot.matches_image(folder.join(name)).expect("written"));
            // And in the smallest window the app allows.
            let mut drawn = iced_test::Simulator::with_size(self::settings(), (1040.0, 664.0), app.view());
            let snapshot = drawn.snapshot(&style::theme()).expect("a snapshot");
            assert!(snapshot.matches_image(folder.join(format!("{name}-small"))).expect("written"));
        }
        // And some of them in the light theme.
        style::set(true);
        for (screen, name) in LIGHT {
            let mut app = pictured(screen, name);
            app.look.dark = false;
            let mut drawn = iced_test::Simulator::with_size(settings(), (1040.0, 664.0), app.view());
            let snapshot = drawn.snapshot(&style::theme()).expect("a snapshot");
            assert!(snapshot.matches_image(folder.join(format!("{name}-light"))).expect("written"));
        }
        style::set(false);
    }
}
