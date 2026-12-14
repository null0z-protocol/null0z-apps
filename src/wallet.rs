//! The wallet program the app drives (the coin's design/usability.md, "Separate programs underneath"): the same
//! `wallet` that `start` runs, beside this program, on the same folder (`words`, `address`, `store`, `peers`,
//! `run`), so a wallet made by either opens in the other. Once the words are sealed it is `wallet serve`, a process
//! of its own that keeps what reading the wallet takes and makes the spend keys for each payment alone, so this
//! one holds no key (the coin's design/wallet-service.md).

use rpc::Json;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::{fmt, fs};

/// A secret held in memory: the 24 words or the passphrase. Its bytes are overwritten when it is dropped, and it
/// never shows in `Debug` output.
#[derive(Clone, Default, PartialEq)]
pub struct Secret(pub String);

impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Secret")
    }
}

/// The folder everything is kept in: the one named first on the command line, or `data` beside this program.
pub fn folder() -> PathBuf {
    std::env::args_os().nth(1).map_or_else(
        || {
            std::env::current_exe()
                .ok()
                .and_then(|exe| Some(exe.parent()?.join("data")))
                .unwrap_or_else(|| "data".into())
        },
        PathBuf::from,
    )
}

/// What the wallet program prints for these arguments, given `input` to read if it needs the words; its error
/// text if it fails.
pub fn run(args: &[&str], input: Option<&Secret>) -> Result<String, String> {
    let mut child = program()?
        .args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let (Some(input), Some(mut to)) = (input, child.stdin.take()) {
        to.write_all(input.0.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        String::from_utf8(out.stdout).map_err(|e| e.to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Readies the folder as `start`'s first run does: the release's peers copied once, Run a node off.
pub fn settle(folder: &Path) -> Result<(), String> {
    let settled = || -> std::io::Result<()> {
        fs::create_dir_all(folder)?;
        // The nodes to join first come with a release, beside this program, and are copied once, as Null0z.cmd
        // copies them for `start`.
        let given = std::env::current_exe()?.with_file_name("peers");
        if !folder.join("peers").exists() && given.exists() {
            fs::copy(given, folder.join("peers"))?;
        }
        fs::write(folder.join("run"), "off")
    };
    settled().map_err(|e| e.to_string())
}

/// The node the wallet reads the chain from: the first in `peers` that takes a connection, so one that is down does
/// not stop the wallet, or the first of them if none does.
pub fn node_at(folder: &Path) -> Option<String> {
    let peers = fs::read_to_string(folder.join("peers")).ok()?;
    peers.split_whitespace().find(|peer| answers(peer)).or_else(|| peers.split_whitespace().next()).map(str::to_owned)
}

/// Whether the node named as `<address>` or `<address>=<name>` takes a connection within three seconds.
fn answers(node: &str) -> bool {
    let place = node.split('=').next().unwrap_or(node);
    let within = std::time::Duration::from_secs(3);
    place.to_socket_addrs().is_ok_and(|mut all| all.any(|at| TcpStream::connect_timeout(&at, within).is_ok()))
}

/// The wallet program, beside this one, to be started with no window of its own.
fn program() -> Result<Command, String> {
    let beside = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("wallet");
    let mut wallet = Command::new(beside.with_extension(std::env::consts::EXE_EXTENSION));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut wallet, 0x0800_0000);
    Ok(wallet)
}

/// `wallet serve` on the folder's store, following the node it reads the chain from. Requests go to it one JSON
/// line each; a thread of its own reads its answers and events. Dropped, its input closes, and it wipes what it
/// keeps and ends.
#[derive(Debug)]
pub struct Service {
    /// Which service this is, so an event of one that ended is not taken for the next one's.
    pub run: u64,
    /// The node it follows, fixed when it starts.
    pub node: String,
    input: Mutex<ChildStdin>,
    /// The requests not yet answered, by id.
    asked: Arc<Mutex<HashMap<u64, mpsc::Sender<Answer>>>>,
    next: AtomicU64,
    events: Arc<Mutex<mpsc::Receiver<Event>>>,
}

/// The service's answer: its `ok` object, or its refusal.
pub type Answer = Result<Json, Refusal>;

/// A refusal: the service's error code, such as `passphrase`, `funds` or `relays`, and its words.
#[derive(Clone, Debug)]
pub struct Refusal {
    /// The error's code.
    pub code: String,
    /// Why, as the wallet says it.
    pub message: String,
}

/// What the service tells unasked.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// How it stands with the chain.
    Node(Chain),
    /// It sat idle and wiped what it kept.
    Locked,
    /// It ended.
    Ended,
}

/// How the service stands with the chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chain {
    /// Reading it, to this height if the service says one: minutes the first time, and nothing is known of the
    /// balances until it is done.
    Reading(Option<u64>),
    /// Read to the node's last block, at this height.
    Read(u64),
    /// The node cannot be reached; the service tries again every ten seconds.
    Unreachable,
}

/// A request's value.
pub enum Value<'a> {
    /// A string, the passphrase or the words among them.
    Text(&'a str),
    /// A whole number.
    Number(u64),
    /// `true`.
    Yes,
}

/// The services started, so each has a number of its own.
static RUNS: AtomicU64 = AtomicU64::new(0);

impl Service {
    /// Starts the service for the folder's wallet, reading the chain from `node_at`.
    pub fn start(folder: &Path) -> Result<Self, String> {
        let node = node_at(folder).ok_or_else(|| crate::words::word("error.no_node").to_owned())?;
        // What the wallet says as it works goes to its standard error, which nothing here reads.
        let mut child = program()?
            .arg("serve")
            .arg(folder.join("store"))
            .arg(&node)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Refusal::ended().message);
        };
        let asked = Arc::new(Mutex::new(HashMap::<u64, mpsc::Sender<Answer>>::new()));
        let (tell, events) = mpsc::channel();
        let waiting = Arc::clone(&asked);
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                let Some(json) = rpc::parse(&line) else { continue };
                let told = match (json.get("id").number(), json.get("event").text()) {
                    (Some(id), None) => {
                        if let Some(to) = held(&waiting).remove(&id) {
                            let _ = to.send(answer(json));
                        }
                        continue;
                    }
                    (None, Some("node")) => Event::Node(match json.get("state").text() {
                        Some("up_to_date") => Chain::Read(json.get("height").number().unwrap_or(0)),
                        Some("unreachable") => Chain::Unreachable,
                        _ => Chain::Reading(json.get("height").number()),
                    }),
                    (None, Some("locked")) => Event::Locked,
                    _ => continue,
                };
                let _ = tell.send(told);
            }
            // Each request still waiting is answered by its sender's drop.
            held(&waiting).clear();
            let _ = tell.send(Event::Ended);
            let _ = child.wait();
        });
        let events = Arc::new(Mutex::new(events));
        Ok(Self {
            run: RUNS.fetch_add(1, Ordering::Relaxed),
            node,
            input: Mutex::new(input),
            asked,
            next: 1.into(),
            events,
        })
    }

    /// The answer to `call` with `fields`. The request is written whole into a `Secret`, which is wiped.
    pub fn ask(&self, call: &str, fields: &[(&str, Value)]) -> Answer {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let size: usize = fields
            .iter()
            .map(|(key, value)| key.len() + 8 + if let Value::Text(text) = value { 6 * text.len() } else { 24 })
            .sum();
        // Made at its size, so writing it leaves no smaller copy behind.
        let mut line = Secret(String::with_capacity(size + call.len() + 48));
        let _ = write!(line.0, r#"{{"id":{id},"call":"{call}""#);
        for (key, value) in fields {
            let _ = write!(line.0, r#","{key}":"#);
            match value {
                Value::Text(text) => quoted(&mut line.0, text),
                Value::Number(number) => {
                    let _ = write!(line.0, "{number}");
                }
                Value::Yes => line.0.push_str("true"),
            }
        }
        line.0.push_str("}\n");
        let (to, answered) = mpsc::channel();
        held(&self.asked).insert(id, to);
        let mut input = held(&self.input);
        input.write_all(line.0.as_bytes()).and_then(|()| input.flush()).map_err(|_| Refusal::ended())?;
        drop(input);
        answered.recv().unwrap_or_else(|_| Err(Refusal::ended()))
    }

    /// Where its events are taken from, one at a time, without holding the service itself.
    pub fn events(&self) -> Arc<Mutex<mpsc::Receiver<Event>>> {
        Arc::clone(&self.events)
    }
}

/// The next event, waiting for it; `Ended` once the service has.
pub fn event(events: &Mutex<mpsc::Receiver<Event>>) -> Event {
    held(events).recv().unwrap_or(Event::Ended)
}

impl Refusal {
    /// The service ended or could not be reached.
    fn ended() -> Self {
        Self { code: "ended".into(), message: crate::words::word("error.ended").into() }
    }
}

/// An answer line's `ok`, or its error.
fn answer(json: Json) -> Answer {
    let Json::Object(fields) = json else { return Err(Refusal::ended()) };
    for (key, value) in fields {
        match key.as_str() {
            "ok" => return Ok(value),
            "error" => {
                let text = |key| value.get(key).text().unwrap_or_default().to_owned();
                return Err(Refusal { code: text("code"), message: text("message") });
            }
            _ => {}
        }
    }
    Err(Refusal::ended())
}

/// Writes `text` into `line` as a JSON string, escaping in place so no copy is made.
fn quoted(line: &mut String, text: &str) {
    line.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => line.extend(['\\', c]),
            c if u32::from(c) < 0x20 => {
                let _ = write!(line, "\\u{:04x}", u32::from(c));
            }
            c => line.push(c),
        }
    }
    line.push('"');
}

/// A lock, even one a thread that panicked held: what it guards stays whole.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The wallet's balances as the service reads them.
#[derive(Clone, Debug)]
pub struct Balances {
    /// The private balance in NLZ.
    pub private: String,
    /// The public balance in NLZ.
    pub public: String,
    /// How many older notes move first at the next payment (protocol 15; none before it).
    pub moves: u64,
    /// The mining rewards not yet spendable, in NLZ, and the first block one of them can be spent at.
    pub mining: Option<(String, u64)>,
    /// The notes of a pool too old to spend from until they are moved, in NLZ; in no balance meanwhile.
    pub older: Option<String>,
}

/// The balances, read from the service.
pub fn balances(service: &Service) -> Result<Balances, Refusal> {
    let ok = service.ask("balance", &[])?;
    let units = |key| ok.get(key).number().unwrap_or(0);
    let mining = ok.get("ripens_at").number().filter(|_| units("waiting") > 0).map(|at| (coins(units("waiting")), at));
    let older = Some(units("moving")).filter(|older| *older > 0).map(coins);
    Ok(Balances {
        private: coins(units("private")),
        public: coins(units("public")),
        moves: units("moves"),
        mining,
        older,
    })
}

/// The wallet's first private address and its first public one.
pub fn addresses(service: &Service) -> Result<(String, String), Refusal> {
    let ok = service.ask("addresses", &[])?;
    let first = |key| ok.get(key).param(0).get("whole").text().unwrap_or_default().to_owned();
    Ok((first("private"), first("public")))
}

/// The fee a payment of `amount` to `to` would pay, or with `shield` a move of it into the private balance.
pub fn fee(service: &Service, to: &str, amount: u64, shield: bool) -> Result<u64, Refusal> {
    let amount = ("amount", Value::Number(amount));
    let ok = if shield {
        service.ask("fee", &[("for", Value::Text("move")), ("direction", Value::Text("shield")), amount])?
    } else {
        service.ask("fee", &[("for", Value::Text("send")), ("to", Value::Text(to)), amount])?
    };
    ok.get("fee").number().ok_or_else(Refusal::ended)
}

/// Proves and sends a payment of `amount` to `to` with `memo`, from the private balance or, to a public address,
/// in the open; or with `shield` moves it from the public balance into the private one. Sent by relays, or with
/// `direct` to the node as it is. The passphrase makes the spend keys for this payment alone.
pub fn pay(
    service: &Service,
    passphrase: &Secret,
    payment: (&str, u64, &str),
    shield: bool,
    direct: bool,
) -> Result<(), Refusal> {
    let (to, amount, memo) = payment;
    let mut fields = vec![("passphrase", Value::Text(&passphrase.0)), ("amount", Value::Number(amount))];
    if shield {
        fields.push(("direction", Value::Text("shield")));
    } else {
        fields.extend([("to", Value::Text(to)), ("memo", Value::Text(memo))]);
    }
    if direct {
        fields.push(("direct", Value::Yes));
    }
    service.ask(if shield { "move" } else { "send" }, &fields).map(drop)
}

/// Units in one NLZ.
const COIN: u64 = 100_000_000;

/// The least fee in units, `tx::fee_floor` for two outputs: what the wallet pays for a payment of one or two notes
/// while blocks are less than half full. Provisional, as the coin's is.
pub const FEE: u64 = 1_000;

/// The most fee in units: the floor for sixteen outputs, eight steps, at the 16 times it rises to as blocks fill
/// (`Ledger::scale`). Until the wallet has priced a payment, its review says "up to" this.
pub const MOST: u64 = 8 * FEE * 16;

/// The most fee a move from the public balance into the private one pays: the floor at 16 times.
pub const SHIELD_MOST: u64 = FEE * 16;

/// An amount typed in NLZ, such as `12.5`, in units; `None` if it is not one.
pub fn units(text: &str) -> Option<u64> {
    let (whole, part) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.len() + part.len() == 0 || part.len() > 8 || !digits(whole) || !digits(part) {
        return None;
    }
    let whole: u64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let part: u64 = format!("{part:0<8}").parse().ok()?;
    whole.checked_mul(COIN)?.checked_add(part)
}

/// Units as NLZ, with no trailing zeros.
pub fn coins(units: u64) -> String {
    let part = format!("{:08}", units % COIN);
    let part = part.trim_end_matches('0');
    if part.is_empty() { (units / COIN).to_string() } else { format!("{}.{part}", units / COIN) }
}

/// Whether an address's text is a public one: Bech32m under a network's prefix, which a private address's text
/// never is (the coin's `tx::address`).
pub fn public(address: &str) -> bool {
    let address = address.trim().to_lowercase();
    ["nlz1", "tnlz1", "rnlz1"].iter().any(|prefix| address.starts_with(prefix))
}

/// A line of Activity: a payment sent or moved, or a note or coin received, as the wallet lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// What it was, as a name in the words file: `activity.kind.sent`, `.received` or `.mined`.
    pub kind: &'static str,
    /// Its amount in units.
    pub amount: u64,
    /// Whether it came in.
    pub came: bool,
    /// The block it was mined in, or for a reward not yet spendable the block that made it.
    pub block: Option<u64>,
    /// Whether it is mined and, for a reward, spendable.
    pub mined: bool,
    /// Its memo.
    pub memo: String,
}

/// Activity, newest first: the service's `activity`, but for payments the chain dropped. A payment to the wallet's
/// own public address `home` is a move to public.
pub fn activity(service: &Service, home: &str) -> Result<Vec<Entry>, Refusal> {
    let ok = service.ask("activity", &[("from", Value::Number(0)), ("count", Value::Number(200))])?;
    Ok(entries(&ok, home))
}

/// The entries of an `activity` answer.
pub fn entries(ok: &Json, home: &str) -> Vec<Entry> {
    let Json::List(items) = ok.get("items") else { return Vec::new() };
    let entry = |item: &Json| {
        let (kind, came) = match item.get("kind").text()? {
            "received" => ("activity.kind.received", true),
            "mined" => ("activity.kind.mined", true),
            "sent" => ("activity.kind.sent", false),
            "shielded" => ("activity.kind.shielded", false),
            "unshielded" if item.get("to").text() == Some(home) => ("activity.kind.unshielded", false),
            "unshielded" => ("activity.kind.sent_public", false),
            _ => return None,
        };
        let state = item.get("state").text()?;
        (state != "dropped").then(|| Entry {
            kind,
            amount: item.get("amount").number().unwrap_or(0),
            came,
            block: item.get("height").number(),
            mined: state == "mined",
            memo: item.get("memo").text().unwrap_or_default().to_owned(),
        })
    };
    items.iter().filter_map(entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_is_read_from_the_services_answer() {
        let ok = rpc::parse(
            r#"{"items":[
            {"kind":"sent","id":"ab","amount":250000000,"fee":1000,"height":null,"memo":"","state":"waiting","to":"9f2c"},
            {"kind":"unshielded","id":"cd","amount":50000000,"fee":1000,"height":40,"memo":"","state":"mined","to":"tnlz1home"},
            {"kind":"sent","id":"ef","amount":300000000,"fee":1000,"height":10,"memo":"","state":"dropped","to":"9f2c"},
            {"kind":"mined","id":"reward-35","amount":2327500000,"fee":0,"height":35,"memo":"","state":"waiting","ripens_at":56},
            {"kind":"received","id":"12","amount":100000000,"fee":0,"height":31,"memo":"Rent, December","state":"mined"}]}"#,
        )
        .expect("JSON");
        let entries = entries(&ok, "tnlz1home");
        let shown: Vec<_> = entries.iter().map(|entry| (entry.kind, entry.amount, entry.block, entry.mined)).collect();
        assert_eq!(
            shown,
            [
                ("activity.kind.sent", 250_000_000, None, false),
                ("activity.kind.unshielded", 50_000_000, Some(40), true),
                ("activity.kind.mined", 2_327_500_000, Some(35), false),
                ("activity.kind.received", 100_000_000, Some(31), true),
            ]
        );
        assert_eq!(entries[3].memo, "Rent, December");
    }

    #[test]
    fn a_request_is_written_as_json_the_service_reads() {
        let mut line = String::new();
        quoted(&mut line, "pass \"word\"\\\n\u{1}é");
        assert_eq!(
            rpc::parse(&line).and_then(|json| json.text().map(str::to_owned)),
            Some("pass \"word\"\\\n\u{1}é".to_owned())
        );
        let answered = answer(
            rpc::parse(r#"{"id":3,"error":{"code":"relays","message":"relays: fewer than three"}}"#).expect("JSON"),
        );
        assert!(answered.is_err_and(|refusal| refusal.code == "relays"));
        let answered = answer(rpc::parse(r#"{"id":3,"ok":{"fee":2000}}"#).expect("JSON"));
        assert_eq!(answered.ok().and_then(|ok| ok.get("fee").number()), Some(2000));
    }

    #[test]
    fn amounts_are_read_and_shown_in_nlz() {
        assert_eq!(units("12.5"), Some(1_250_000_000));
        assert_eq!(units(".00001"), Some(FEE));
        assert_eq!(units(" 3 "), Some(300_000_000));
        for wrong in ["", ".", "1.123456789", "-1", "1,5", "1e3", "99999999999999999999"] {
            assert_eq!(units(wrong), None, "{wrong}");
        }
        assert_eq!(coins(1_250_000_000), "12.5");
        assert_eq!(coins(FEE), "0.00001");
        assert_eq!(coins(300_000_000), "3");
        assert_eq!(coins(MOST), "0.00128");
    }
}
