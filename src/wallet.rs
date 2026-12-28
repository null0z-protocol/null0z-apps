//! The wallet program the app drives: the same `wallet` that `start` runs, beside this program, on the same folder
//! (`words`, `address`, `store`, `peers`, `run`), so a wallet made by either opens in the other. Once the words are
//! sealed it is `wallet serve`, a process of its own that keeps what reading the wallet takes and makes the spend keys
//! for each payment alone, so this one holds no key.

use crate::people::stopped;
use crate::words::{said, word};
use rpc::Json;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};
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

/// The folder everything is kept in: the one named first on the command line, or `data` beside this program. A link
/// (`site::link`) names none.
pub fn folder() -> PathBuf {
    let named = std::env::args_os().nth(1).filter(|arg| !arg.to_string_lossy().starts_with("nlz:"));
    named.map_or_else(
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

/// A new wallet's words, with its birthday: the height below which it was paid nothing, from which it reads the
/// chain and opens with its balance at once. With no state in the release that is the first block; a wallet program
/// that does not say it gives none, and the wallet reads the chain whole.
pub fn made() -> Result<(Secret, Option<u64>), String> {
    // Asked before the words are made, so the height is never above what they can have been paid at.
    let height = run(&["birthday"], None).ok().and_then(|said| born(&said));
    Ok((Secret(run(&["new"], None)?), height))
}

/// The height `wallet birthday` printed, the first block if it printed nothing.
fn born(said: &str) -> Option<u64> {
    if said.trim().is_empty() { Some(0) } else { said.trim().parse().ok() }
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

/// The nodes the wallet reads the chain from, the one with most work taken: the first in `peers` that takes a
/// connection, so one that is down does not stop the wallet, or the first of them if none does; and before it this
/// computer's own at `own`, the port it took, read with no relays between and taking no place at a server's, whose
/// places for one home's links are few. Not otherwise: a refused link here costs seconds a read.
pub fn node_at(folder: &Path, own: Option<u16>) -> Option<String> {
    let peers = fs::read_to_string(folder.join("peers")).ok()?;
    let first = peers.split_whitespace().find(|peer| answers(peer)).or_else(|| peers.split_whitespace().next())?;
    // The one that answers first, then the others: the wallet falls back on them, and asks two whether this
    // computer can be reached.
    let far: Vec<&str> = std::iter::once(first).chain(peers.split_whitespace().filter(|peer| *peer != first)).collect();
    let far = far.join(",");
    Some(own.map_or_else(|| far.clone(), |port| format!("{},{far}", self::own(port))))
}

/// Keeps what the wallet says as it works in `file`, begun afresh each start as `node.log` is, each line with the
/// time (UTC). The wallet says no passphrase, words or key there: its lines are steps, the nodes' errors and the
/// files'. Two name a payment, its amount (`paying ... and a fee of ...`) and the relays it went by (`sent ...`),
/// which the store keeps sealed: they are left out, so the log holds nothing the store hides.
fn log(said: impl std::io::Read + Send + 'static, file: &Path) {
    let Ok(mut file) = fs::File::create(file) else { return };
    std::thread::spawn(move || {
        for line in BufReader::new(said).lines() {
            let Ok(line) = line else { break };
            if (line.starts_with("paying ") && line.contains(" and a fee of ")) || line.starts_with("sent") {
                continue;
            }
            let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let at = seconds % 86_400;
            let _ = writeln!(file, "[{:02}:{:02}:{:02}] {line}", at / 3600, at / 60 % 60, at % 60);
        }
    });
}

/// Whether the node named as `<address>` or `<address>=<name>` takes a connection within three seconds.
fn answers(node: &str) -> bool {
    let place = node.split('=').next().unwrap_or(node);
    let within = std::time::Duration::from_secs(3);
    place.to_socket_addrs().is_ok_and(|mut all| all.any(|at| TcpStream::connect_timeout(&at, within).is_ok()))
}

/// The program `name` beside this one. Missing, the likeliest reason is an app opened from inside its zip, where
/// Windows unpacks it alone, so that is what is said.
pub fn beside(name: &str) -> Result<PathBuf, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(name);
    let path = path.with_extension(std::env::consts::EXE_EXTENSION);
    if path.exists() { Ok(path) } else { Err(crate::words::said("error.beside", &[("name", name)])) }
}

/// The wallet program, beside this one, to be started with no window of its own.
fn program() -> Result<Command, String> {
    let mut wallet = Command::new(beside("wallet")?);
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
    /// The nodes it reads the chain from, the first one first: as it was started, or as `use_node` had it since.
    nodes: Mutex<String>,
    /// Those nodes as it was started.
    started: String,
    /// Its input and its process: what ending it takes.
    ending: Arc<Ending>,
    /// The requests not yet answered, by id.
    asked: Arc<Mutex<HashMap<u64, mpsc::Sender<Answer>>>>,
    next: AtomicU64,
    events: Arc<Mutex<mpsc::Receiver<Event>>>,
    /// How many times it has read the chain to its end, and how many it had when the wallet was last opened.
    followed: Arc<AtomicU64>,
    opened: AtomicU64,
}

/// The service's input, closed to end it, and its process, ended outright if it has not left soon after.
#[derive(Debug)]
struct Ending {
    input: Mutex<Option<ChildStdin>>,
    child: Mutex<Child>,
}

impl Ending {
    /// Ends the service: its input closed, on which it wipes what it holds and leaves; two seconds for it to do
    /// so, in which a payment being sent finishes its write; then the process ended, so none outlives the app with
    /// a wallet open. The store and the words are each written to a new file and renamed, so ending it mid-write
    /// leaves the old file or the new one whole.
    fn leave(&self) {
        drop(held(&self.input).take());
        let mut child = held(&self.child);
        let until = Instant::now() + Duration::from_secs(2);
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        // An error here means it left already.
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for Service {
    /// A service let go while the app runs on is ended on a thread of its own, so nothing waits for it.
    fn drop(&mut self) {
        let ending = Arc::clone(&self.ending);
        std::thread::spawn(move || ending.leave());
    }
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
#[derive(Clone, Debug)]
pub enum Event {
    /// How it stands with the chain.
    Node(Chain),
    /// The public payments that relays have signed and no block holds yet, all of them: those coming to this wallet,
    /// and its own.
    Arriving(Vec<Entry>),
    /// The step a payment is at, counted from 0: made ready, proven or signed, sent.
    Step(usize),
    /// Whether a relay with a bond runs a newer protocol than the wallet, which then needs an update.
    Update(bool),
    /// It sat idle and wiped what it kept.
    Locked,
    /// It ended.
    Ended,
}

/// How the service stands with the chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chain {
    /// Reading it, to this height of the second, the chain's last block, as far as the service says them: minutes
    /// the first time, and a payment made since is not known until it is done.
    Reading(Option<u64>, Option<u64>),
    /// Read to the node's last block, at this height.
    Read(u64),
    /// The node cannot be reached; the service tries again every ten seconds.
    Unreachable,
    /// The relays have later blocks that this wallet does not take: it was away too long, or the clock is wrong.
    TooOld,
    /// The chain goes on by newer rules than this wallet knows.
    Outdated,
}

/// A request's value.
pub enum Value<'a> {
    /// A string, the passphrase or the words among them.
    Text(&'a str),
    /// A whole number.
    Number(u64),
    /// `true`.
    Yes,
    /// An object, as [`object`] writes it.
    Json(&'a str),
    /// The people one payment pays.
    People(&'a [Payee]),
}

/// A person a payment pays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Payee {
    /// Their address.
    pub to: String,
    /// How much, in units.
    pub amount: u64,
    /// What they alone read with it.
    pub memo: String,
}

/// The services started, so each has a number of its own.
static RUNS: AtomicU64 = AtomicU64::new(0);

impl Service {
    /// Starts the service for the folder's wallet, reading the chain from `node_at`.
    pub fn start(folder: &Path, own: Option<u16>) -> Result<Self, String> {
        let node = node_at(folder, own).ok_or_else(|| crate::words::word("error.no_node").to_owned())?;
        // What the wallet says as it works goes to its standard error, kept in `wallet.log` (`log`).
        let mut child = program()?
            .arg("serve")
            .arg(folder.join("store"))
            .arg(&node)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (Some(input), Some(output), Some(said)) = (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(Refusal::ended().message);
        };
        log(said, &folder.join("wallet.log"));
        let asked = Arc::new(Mutex::new(HashMap::<u64, mpsc::Sender<Answer>>::new()));
        let (tell, events) = mpsc::channel();
        let waiting = Arc::clone(&asked);
        let followed = Arc::new(AtomicU64::new(0));
        let reads = Arc::clone(&followed);
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                let Some(json) = rpc::parse(&line) else { continue };
                let told = match (json.get("id").number(), json.get("event").text()) {
                    (Some(id), None) => {
                        // Told with the events, so the last list the wallet wrote is the last the app hears.
                        if let Some(list) = arriving(json.get("ok")) {
                            let _ = tell.send(Event::Arriving(list));
                        }
                        if let Some(to) = held(&waiting).remove(&id) {
                            let _ = to.send(answer(json));
                        }
                        continue;
                    }
                    // Before its proof a payment waits for the chain to be read (`reading`, `chain`), its first step.
                    (Some(_), Some("proving")) => Event::Step(1),
                    (Some(_), Some("sending")) => Event::Step(2),
                    (None, Some("node")) => Event::Node(match json.get("state").text() {
                        Some("up_to_date") => {
                            reads.fetch_add(1, Ordering::Relaxed);
                            Chain::Read(json.get("height").number().unwrap_or(0))
                        }
                        Some("unreachable") => Chain::Unreachable,
                        Some("too_old") => Chain::TooOld,
                        Some("outdated") => Chain::Outdated,
                        _ => Chain::Reading(json.get("height").number(), json.get("end").number()),
                    }),
                    (None, Some("arriving")) => Event::Arriving(arriving(&json).unwrap_or_default()),
                    (None, Some("update")) => Event::Update(matches!(json.get("needed"), rpc::Json::Bool(true))),
                    (None, Some("locked")) => Event::Locked,
                    _ => continue,
                };
                let _ = tell.send(told);
            }
            // Each request still waiting is answered by its sender's drop.
            held(&waiting).clear();
            let _ = tell.send(Event::Ended);
        });
        let events = Arc::new(Mutex::new(events));
        Ok(Self {
            run: RUNS.fetch_add(1, Ordering::Relaxed),
            nodes: Mutex::new(node.clone()),
            started: node,
            ending: Arc::new(Ending { input: Mutex::new(Some(input)), child: Mutex::new(child) }),
            asked,
            next: 1.into(),
            events,
            followed,
            opened: 0.into(),
        })
    }

    /// The answer to `call` with `fields`. The request is written whole into a `Secret`, which is wiped.
    pub fn ask(&self, call: &str, fields: &[(&str, Value)]) -> Answer {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        if matches!(call, "unlock" | "restore") {
            self.opened.store(self.followed.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        let size: usize = fields
            .iter()
            .map(|(key, value)| {
                let text = match value {
                    Value::Text(text) => 6 * text.len(),
                    Value::Json(json) => json.len(),
                    Value::People(people) => people.iter().map(|one| 6 * (one.to.len() + one.memo.len()) + 64).sum(),
                    Value::Number(_) | Value::Yes => 24,
                };
                key.len() + 8 + text
            })
            .sum();
        // Made at its size, so writing it leaves no smaller copy behind.
        let mut line = Secret(String::with_capacity(size + call.len() + 48));
        let _ = write!(line.0, r#"{{"id":{id},"call":"{call}""#);
        for (key, value) in fields {
            let _ = write!(line.0, r#","{key}":"#);
            written(&mut line.0, value);
        }
        line.0.push_str("}\n");
        let (to, answered) = mpsc::channel();
        held(&self.asked).insert(id, to);
        let mut input = held(&self.ending.input);
        let written = input.as_mut().map(|input| input.write_all(line.0.as_bytes()).and_then(|()| input.flush()));
        drop(input);
        if !matches!(written, Some(Ok(()))) {
            held(&self.asked).remove(&id);
            return Err(Refusal::ended());
        }
        answered.recv().unwrap_or_else(|_| Err(Refusal::ended()))
    }

    /// The nodes it reads the chain from, the first one first.
    pub fn nodes(&self) -> String {
        held(&self.nodes).clone()
    }

    /// Whether it reads from this computer's node, at `port`, before any other.
    pub fn reads_own(&self, port: u16) -> bool {
        held(&self.nodes).split(',').next() == Some(&own(port))
    }

    /// Ends the service and waits until its process is gone: what Quit does, since the app leaves right after.
    pub fn stop(&self) {
        self.ending.leave();
    }

    /// Whether the service's process has left.
    #[cfg(test)]
    pub fn left(&self) -> bool {
        !matches!(held(&self.ending.child).try_wait(), Ok(None))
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
                let (code, message) = (text("code"), text("message"));
                // The wallet has one code for a node out of reach and for a chain it still reads: told apart here, as
                // only the first may have let a payment leave.
                if code == "node" && message.contains("not read yet") {
                    let message = crate::words::word("send.reading").to_owned();
                    return Err(Refusal { code: "unread".to_owned(), message });
                }
                return Err(Refusal { code, message: plain(message) });
            }
            _ => {}
        }
    }
    Err(Refusal::ended())
}

/// A refusal as this app says it: an older wallet program's wait for coins to move names its own command, which no
/// one here types.
fn plain(message: String) -> String {
    if message.starts_with("too little in the newest pool") {
        return word("send.error.pools").to_owned();
    }
    message
}

/// Writes `value` into `line` as JSON.
fn written(line: &mut String, value: &Value) {
    match value {
        Value::Text(text) => quoted(line, text),
        Value::Number(number) => {
            let _ = write!(line, "{number}");
        }
        Value::Yes => line.push_str("true"),
        Value::Json(json) => line.push_str(json),
        Value::People(people) => listed(line, people),
    }
}

/// `fields` as a JSON object.
pub fn object(fields: &[(&str, Value)]) -> String {
    let mut line = String::from("{");
    for (at, (name, value)) in fields.iter().enumerate() {
        line.push_str(if at == 0 { "" } else { "," });
        quoted(&mut line, name);
        line.push(':');
        written(&mut line, value);
    }
    line + "}"
}

/// Writes `people` into `line` as the JSON list `send` and `fee` take.
fn listed(line: &mut String, people: &[Payee]) {
    line.push('[');
    for (at, person) in people.iter().enumerate() {
        line.push_str(if at == 0 { r#"{"to":"# } else { r#",{"to":"# });
        quoted(line, &person.to);
        let _ = write!(line, r#","amount":{},"memo":"#, person.amount);
        quoted(line, &person.memo);
        line.push('}');
    }
    line.push(']');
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
    /// What of the private one can be spent now, in units: less while its notes are in a payment not yet mined.
    pub private_ready: u64,
    /// The public balance in NLZ.
    pub public: String,
    /// What of it can be spent now, in units: less while coins of it are in a payment not yet mined.
    pub public_ready: u64,
    /// How many older notes move first at the next payment (protocol 15; none before it).
    pub moves: u64,
    /// The mining rewards not yet spendable, in NLZ, and the first block one of them can be spent at.
    pub mining: Option<(String, u64)>,
    /// The notes of a pool too old to spend from until they are moved, in NLZ; in no balance meanwhile.
    pub older: Option<String>,
    /// While coins wait to move into a pool a payment spends from: the part of the private balance a payment can
    /// spend now and the coins still moving, both in NLZ, and the seconds until they have moved, which the wallet
    /// works out from the drawn heights.
    pub later: Option<(String, String, u64)>,
    /// Whether the wallet pays a public address from the public coins when asked to: an older one pays it from
    /// the private notes whatever is asked, so the choice is offered only when this is so.
    pub pays_public: bool,
    /// Whether the wallet is still reading the chain since it was opened: these are then the figures of its last time.
    pub reading: bool,
}

/// The balances, read from the service.
pub fn balances(service: &Service) -> Result<Balances, Refusal> {
    let ok = service.ask("balance", &[])?;
    let units = |key| ok.get(key).number().unwrap_or(0);
    let mining = ok.get("ripens_at").number().filter(|_| units("waiting") > 0).map(|at| (coins(units("waiting")), at));
    let older = Some(units("moving")).filter(|older| *older > 0).map(coins);
    // A wallet that pays from the newest pool alone counts the pool before's coins in `private` and not in `ready`;
    // one that pays from both has `ready` equal to `private`. Either way the coins of older pools are in `moving`.
    let private = units("private");
    let ready = ok.get("ready").number().unwrap_or(private).min(private);
    let still = private - ready + units("moving");
    let later = ok.get("ready_in").number().filter(|_| still > 0).map(|seconds| (coins(ready), coins(still), seconds));
    Ok(Balances {
        private: coins(private),
        // An older wallet names no such part.
        private_ready: ok.get("private_ready").number().unwrap_or(private),
        public: coins(units("public")),
        // An older wallet names no such part.
        public_ready: ok.get("public_ready").number().unwrap_or_else(|| units("public")),
        moves: units("moves"),
        mining,
        older,
        later,
        pays_public: matches!(ok.get("pays_public"), Json::Bool(true)),
        reading: matches!(ok.get("reading"), Json::Bool(true)),
    })
}

/// A relay as the chain has it (`relay-state`).
#[derive(Clone, Debug, Default)]
pub struct Relayed {
    /// The bond a relay posts now.
    pub in_force: u64,
    /// What its bond holds, 0 with none.
    pub bond: u64,
    /// The block its term ends at; `None` while it has no bond.
    pub until: Option<u64>,
    /// Whether the bond comes back at its term's end rather than renew.
    pub leaving: bool,
    /// This period's checks of it: passed, and reported.
    pub passed: u64,
    /// The checks reported, passed or not.
    pub judged: u64,
    /// The block the period's pay comes at.
    pub pay_at: Option<u64>,
}

/// The relay `name` as the chain read so far has it.
pub fn relayed(service: &Service, name: &str) -> Result<Relayed, Refusal> {
    let ok = service.ask("relay-state", &[("name", Value::Text(name))])?;
    let units = |key| ok.get(key).number().unwrap_or(0);
    let checks = |key| ok.get("checks").get(key).number().unwrap_or(0);
    Ok(Relayed {
        in_force: units("in_force"),
        bond: units("bond"),
        until: ok.get("until").number(),
        leaving: matches!(ok.get("leaving"), Json::Bool(true)),
        passed: checks("passed"),
        judged: checks("judged"),
        pay_at: ok.get("pay_at").number(),
    })
}

/// A bond of this wallet's (`relay-mine`), found from its words alone: its relay's name, what it holds, the block
/// its term ends at, and whether it then comes back.
#[derive(Clone, Debug, PartialEq)]
pub struct Bond {
    /// The relay's name, 64 hex digits.
    pub name: String,
    /// What it holds.
    pub holds: u64,
    /// The block its term ends at.
    pub until: u64,
    /// Whether it comes back then rather than renew.
    pub leaving: bool,
}

/// This wallet's live bonds.
pub fn bonds(service: &Service) -> Result<Vec<Bond>, Refusal> {
    let ok = service.ask("relay-mine", &[])?;
    let Json::List(list) = ok.get("bonds") else { return Ok(Vec::new()) };
    Ok(list
        .iter()
        .filter_map(|bond| {
            Some(Bond {
                name: bond.get("name").text()?.to_owned(),
                holds: bond.get("bond").number()?,
                until: bond.get("until").number()?,
                leaving: matches!(bond.get("leaving"), Json::Bool(true)),
            })
        })
        .collect())
}

/// The place nodes on the internet see this computer at with `port`, and whether they reached it there; the code
/// `nodes` while no node answers the question. Takes some seconds.
pub fn reach(service: &Service, port: u16) -> Result<(String, bool), Refusal> {
    let ok = service.ask("reach", &[("port", Value::Number(u64::from(port)))])?;
    let place = ok.get("place").text().unwrap_or_default().to_owned();
    Ok((place, matches!(ok.get("open"), Json::Bool(true))))
}

/// A public address of this wallet's free to hold a relay's bond, which the relay signs its word for.
pub fn owner(service: &Service) -> Result<String, Refusal> {
    let ok = service.ask("relay-owners", &[])?;
    let Json::List(owners) = ok.get("owners") else { return Err(Refusal::ended()) };
    let owner = owners.iter().find_map(Json::text);
    owner.map(str::to_owned).ok_or_else(|| Refusal { code: "owners".to_owned(), message: String::new() })
}

/// Posts `amount` of the private balance as the bond of the relay whose `word` it is, owned by this wallet.
pub fn bond(service: &Service, passphrase: &Secret, word: &str, amount: u64) -> Result<(), Refusal> {
    let fields =
        [("passphrase", Value::Text(&passphrase.0)), ("word", Value::Text(word)), ("amount", Value::Number(amount))];
    service.ask("relay-bond", &fields).map(|_| ())
}

/// Has the chain return the bond of the relay `name` at its term's end rather than renew it.
pub fn end(service: &Service, passphrase: &Secret, name: &str) -> Result<(), Refusal> {
    let fields = [("passphrase", Value::Text(&passphrase.0)), ("name", Value::Text(name))];
    service.ask("relay-end", &fields).map(|_| ())
}

/// This computer's node at `port`, as the wallet takes a node's place.
fn own(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

/// The wallet's own private address and public one, the first of each: where a move and mining pay.
pub fn first(service: &Service) -> Result<(String, String), Refusal> {
    service.ask("addresses", &[]).map(|ok| pair(&ok, 0))
}

/// The newest private address given out and the public one beside it: the first of each until New address is used,
/// and always from a wallet that does not say which it gave last.
pub fn newest(service: &Service) -> Result<(String, String), Refusal> {
    let ok = service.ask("addresses", &[])?;
    let given = ok.get("given").number().and_then(|given| usize::try_from(given).ok());
    Ok(pair(&ok, given.unwrap_or(0)))
}

/// The private and the public address at `at` of an `addresses` answer.
fn pair(ok: &Json, at: usize) -> (String, String) {
    let whole = |key| ok.get(key).param(at).get("whole").text().unwrap_or_default().to_owned();
    (whole("private"), whole("public"))
}

/// The calls the wallet program answers, locked or not; none from one too old to say.
pub fn calls(service: &Service) -> Vec<String> {
    let Ok(ok) = service.ask("calls", &[]) else { return Vec::new() };
    let Json::List(calls) = ok.get("calls") else { return Vec::new() };
    calls.iter().filter_map(|call| call.text().map(str::to_owned)).collect()
}

/// `calls` for a folder whose wallet is locked, asked of a service started for the question alone.
pub fn calls_at(folder: &Path) -> Vec<String> {
    Service::start(folder, None).map_or_else(
        |_| Vec::new(),
        |service| {
            let calls = calls(&service);
            service.stop();
            calls
        },
    )
}

/// Whether `words` are another wallet's than the folder's, asked of `kept` or of a service started for the question
/// alone. Only its plain answer counts: with none, `restore` decides, as it does after.
pub fn others(folder: &Path, kept: Option<&Service>, words: &Secret) -> bool {
    let asked = |service: &Service| {
        let said = service.ask("words-match", &[("words", Value::Text(&words.0))]);
        said.is_ok_and(|ok| matches!(ok.get("matches"), Json::Bool(false)))
    };
    match kept {
        Some(kept) => asked(kept),
        None => Service::start(folder, None).is_ok_and(|service| {
            let others = asked(&service);
            service.stop();
            others
        }),
    }
}

/// Has the wallet read the chain from this computer's node, at `port`, before the others.
pub fn use_node(service: &Service, port: u16) -> Result<(), Refusal> {
    let node = own(port);
    service.ask("use-node", &[("node", Value::Text(&node))])?;
    *held(&service.nodes) = ahead(&service.started, &node);
    Ok(())
}

/// Has the wallet read again from the nodes of the network first, this computer's being stopped: from the first of
/// them, under the name it must prove, since a service started beside this computer's node was started with that
/// one first. A wallet from before this was possible refuses, and goes on as it was.
pub fn leave_node(service: &Service) -> Result<(), Refusal> {
    let Some(far) = service.started.split(',').find(|node| !node.starts_with("127.0.0.1:")) else { return Ok(()) };
    service.ask("use-node", &[("node", Value::Text(far))])?;
    *held(&service.nodes) = ahead(&service.started, far);
    Ok(())
}

/// The nodes `started` with `node` put first, each once.
fn ahead(started: &str, node: &str) -> String {
    std::iter::once(node).chain(started.split(',').filter(|other| *other != node)).collect::<Vec<_>>().join(",")
}

/// The next of the wallet's addresses not given out yet, private and public.
pub fn new_address(service: &Service) -> Result<(String, String), Refusal> {
    let ok = service.ask("new-address", &[])?;
    let whole = |key| ok.get(key).get("whole").text().unwrap_or_default().to_owned();
    Ok((whole("private"), whole("public")))
}

/// A payment request for `address` as text, asking for `amount` units and carrying `memo` where they are given.
pub fn request(service: &Service, address: &str, amount: Option<u64>, memo: &str) -> Result<String, Refusal> {
    let mut fields = vec![("address", Value::Text(address))];
    fields.extend(amount.map(|amount| ("amount", Value::Number(amount))));
    fields.extend((!memo.is_empty()).then_some(("memo", Value::Text(memo))));
    let ok = service.ask("request", &fields)?;
    Ok(ok.get("text").text().unwrap_or_default().to_owned())
}

/// The words sealed again under `new`, if `passphrase` is the one they are under.
pub fn change(service: &Service, passphrase: &Secret, new: &Secret) -> Result<(), Refusal> {
    let fields = [("passphrase", Value::Text(&passphrase.0)), ("new", Value::Text(&new.0))];
    service.ask("change-passphrase", &fields).map(|_| ())
}

/// The fee a payment to `people` would pay. With `public` the public coins pay its one person: a move into the private
/// balance when the address is empty, else a payment to it in the open.
pub fn fee(service: &Service, people: &[Payee], public: bool) -> Result<u64, Refusal> {
    let [one] = people else {
        let ok = service.ask("fee", &[("for", Value::Text("send")), ("people", Value::People(people))])?;
        return ok.get("fee").number().ok_or_else(Refusal::ended);
    };
    let (to, amount) = (one.to.as_str(), ("amount", Value::Number(one.amount)));
    let ok = match (public, to.is_empty()) {
        (true, true) => {
            service.ask("fee", &[("for", Value::Text("move")), ("direction", Value::Text("shield")), amount])?
        }
        (true, false) => {
            let fields =
                [("for", Value::Text("send")), ("to", Value::Text(to)), amount, ("from", Value::Text("public"))];
            service.ask("fee", &fields)?
        }
        (false, _) => service.ask("fee", &[("for", Value::Text("send")), ("to", Value::Text(to)), amount])?,
    };
    ok.get("fee").number().ok_or_else(Refusal::ended)
}

/// Moves every note of an older pool into the newest at once, each in a transaction of its own: the moves then
/// go together, which ties them to one wallet and to this moment, where the drawn times spread them.
pub fn move_now(service: &Service, passphrase: &Secret) -> Result<(), Refusal> {
    let fields = [("passphrase", Value::Text(&passphrase.0)), ("direction", Value::Text("pools")), ("now", Value::Yes)];
    service.ask("move", &fields).map(|_| ())
}

/// Proves and sends a payment to `people`, from the private balance or, to one public address, in the open; or to an
/// empty address moves the amount from the public balance into the private one. Sent by relays, or with
/// `direct` to the node as it is. The passphrase makes the spend keys for this payment alone.
pub fn pay(
    service: &Service,
    passphrase: &Secret,
    people: &[Payee],
    public: bool,
    direct: bool,
) -> Result<String, Refusal> {
    let shield = public && people.iter().all(|one| one.to.is_empty());
    let mut fields = vec![("passphrase", Value::Text(&passphrase.0))];
    match people {
        [one] if shield => {
            fields.extend([("amount", Value::Number(one.amount)), ("direction", Value::Text("shield"))]);
        }
        [one] => fields.extend([
            ("to", Value::Text(&one.to)),
            ("amount", Value::Number(one.amount)),
            ("memo", Value::Text(&one.memo)),
        ]),
        _ => fields.push(("people", Value::People(people))),
    }
    if public && !shield {
        fields.push(("from", Value::Text("public")));
    }
    if direct {
        fields.push(("direct", Value::Yes));
    }
    let sent = service.ask(if shield { "move" } else { "send" }, &fields)?;
    // A payment in several transactions stopped part way: those sent stand, and what is left is said with why.
    if let Some(left) = sent.get("left").number() {
        let (waits, why) = (sent.get("waits").number().unwrap_or(0), sent.get("why").text().unwrap_or_default());
        // Nothing is left to send where the last part alone may be on its way: it waits, as a payment in one part does.
        // And none is sure to have gone where the first part itself may be on its way.
        let code = match (left, sent.get("txid")) {
            (0, _) => "waits",
            (_, Json::Null) => "none",
            _ => "some",
        };
        return Err(Refusal { code: code.to_owned(), message: stopped(people, left, waits, why) });
    }
    Ok(sent.get("txid").text().unwrap_or_default().to_owned())
}

/// Cancels the public payment `id` names in Activity: the wallet pays one of its coins back to itself, sent by relays
/// or with `direct` to the node as it is. Of the two, the first that a block takes stands.
pub fn cancel(service: &Service, passphrase: &Secret, id: &str, direct: bool) -> Result<(), Refusal> {
    let mut fields = vec![("passphrase", Value::Text(&passphrase.0)), ("payment", Value::Text(id))];
    fields.extend(direct.then_some(("direct", Value::Yes)));
    service.ask("cancel", &fields).map(|_| ())
}

/// The most transactions one opening of the wallet moves older coins with.
const RENEWED: usize = 8;

/// How long the moves wait for the wallet's first reading of the chain after it is opened.
const CAUGHT: Duration = Duration::from_secs(600);

/// Moves the coins of pools too old to spend from into the newest, a transaction a note, until none is left, the
/// wallet refuses or a move leaves as many as before. Asked when the wallet is opened, while its passphrase is
/// at hand, and never beside a payment, which the time would link to the coins moved.
pub fn renew(service: &Service, passphrase: &Secret) {
    let fields = [("passphrase", Value::Text(&passphrase.0)), ("direction", Value::Text("pools"))];
    // The wallet reads the chain at once when it is opened, from the height its store was saved at: until it has,
    // it counts the moves due back then, often none.
    let since = Instant::now();
    while service.followed.load(Ordering::Relaxed) <= service.opened.load(Ordering::Relaxed) && since.elapsed() < CAUGHT
    {
        std::thread::sleep(Duration::from_secs(1));
    }
    let left = || balances(service).map_or(0, |balances| balances.moves);
    let mut before = left();
    for _ in 0..RENEWED {
        if before == 0 || service.ask("move", &fields).is_err() {
            break;
        }
        let after = left();
        if after >= before {
            break;
        }
        before = after;
    }
}

/// Units in one NLZ.
const COIN: u64 = 100_000_000;

/// The least fee in units, `tx::fee_floor` for two outputs: what the wallet pays for a payment of one or two notes
/// while blocks are less than half full. Provisional, as the coin's is.
pub const FEE: u64 = 1_000;

/// The most fee in units: the floor for sixteen outputs, eight steps, at the 16 times it rises to as blocks fill
/// (`Ledger::scale`). Until the wallet has priced a payment, its review says "up to" this.
pub const MOST: u64 = 8 * FEE * 16;

/// The most fee the public coins pay, for a move into the private balance or a payment in the open: the floor at 16
/// times.
pub const PUBLIC_MOST: u64 = FEE * 16;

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
    /// The wallet's name for it: for a payment, its transaction's ID.
    pub id: String,
    /// What it was, as a name in the words file: `activity.kind.sent`, `.received` or `.mined`, or of a token or an NFT
    /// `activity.item.bought` and the like.
    pub kind: &'static str,
    /// The token or the NFT it was about, if one.
    pub thing: Option<Thing>,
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
    /// The relays that confirmed it while no block holds it, if the wallet says.
    pub relays: Option<Relays>,
    /// Whether it can be cancelled, or was.
    pub cancel: Cancel,
}

/// A token's coins or an NFT as a line of Activity names it: by its number and its issuer. Of what its maker wrote only a
/// token's name is there, and never without the issuer's address, since anyone can name a token NLZ.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// Of an NFT its number, if its data has one.
    pub number: Option<u64>,
    /// Of a token how much, and its name.
    pub token: Option<(String, String)>,
    /// Who issued it.
    pub issuer: String,
    /// What was asked for it, in units, or 0.
    pub price: u64,
    /// Whether it was done in the private balance.
    pub private: bool,
}

/// How far a public payment is cancelled ([`cancel`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cancel {
    /// Not at all, and it cannot be now.
    #[default]
    No,
    /// Not yet, and it can be.
    Can,
    /// Asked for, and no block holds the payment or its cancel yet.
    Waits,
    /// A block holds the cancel: the payment can be mined no longer.
    Done,
}

impl Entry {
    /// Whether what came in is in the public balance: a coin there goes by its transaction's ID and its place in it,
    /// `<txid>:<place>`, a private one by a number; the relays confirm public payments alone, and tokens, NFTs
    /// and what a contract pays are public unless the wallet says otherwise.
    pub fn to_public(&self) -> bool {
        let open = self.thing.as_ref().map_or(self.kind == "activity.kind.call", |thing| !thing.private);
        self.came && (self.relays.is_some() || self.id.contains(':') || open)
    }

    /// What it was, in the app's words.
    pub fn title(&self) -> String {
        let Some(thing) = &self.thing else { return word(self.kind).to_owned() };
        let what = match (&thing.token, thing.number) {
            (Some(_), _) => word("activity.thing.token").to_owned(),
            (None, Some(number)) => said("activity.thing.nft", &[("number", &number.to_string())]),
            (None, None) => word("activity.thing.one").to_owned(),
        };
        said(self.kind, &[("thing", &what)])
    }
}

/// The relays' word on a public payment that no block holds yet. It is never final: only a block is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relays {
    /// How many signed it.
    pub signed: u64,
    /// How many are registered.
    pub of: u64,
    /// Whether those that signed hold enough of the bonds, as the wallet judges it.
    pub confirmed: bool,
}

/// The relays' word in an item of the wallet's lists; none in an older wallet's.
fn relays(item: &Json) -> Option<Relays> {
    let (signed, of) = (item.get("signed").number()?, item.get("relays").number()?);
    Some(Relays { signed, of, confirmed: matches!(item.get("confirmed"), Json::Bool(true)) })
}

/// The payments arriving that an answer or an event names, as lines of Activity; none if it names no such list.
fn arriving(json: &Json) -> Option<Vec<Entry>> {
    let Json::List(items) = json.get("arriving") else { return None };
    let entry = |item: &Json| {
        let (id, amount, relays) = (item.get("txid").text()?.to_owned(), item.get("amount").number()?, relays(item));
        let came = !matches!(item.get("sent"), Json::Bool(true));
        let kind = if came { "activity.kind.received" } else { "activity.kind.sent_public" };
        Some(Entry {
            id,
            kind,
            thing: None,
            amount,
            came,
            block: None,
            mined: false,
            memo: String::new(),
            relays,
            cancel: Cancel::No,
        })
    };
    Some(items.iter().filter_map(entry).collect())
}

/// What became of a token or an NFT, as a name in the words file.
#[rustfmt::skip]
fn did(became: &str) -> &'static str {
    match became {
        "came"    => "activity.item.came",
        "made"    => "activity.item.made",
        "bought"  => "activity.item.bought",
        "given"   => "activity.item.given",
        "offered" => "activity.item.offered",
        "sold"    => "activity.item.sold",
        "back"    => "activity.item.back",
        "gone"    => "activity.item.gone",
        // A word of a later wallet: the line and its amount are shown all the same.
        _         => "activity.item.changed",
    }
}

/// What was done with a private contract, as a name in the words file.
#[rustfmt::skip]
fn ruled(became: &str) -> &'static str {
    match became {
        "paid_in"    => "activity.kind.rule_paid",
        "taken_back" => "activity.kind.rule_back",
        _            => "activity.kind.rule_called",
    }
}

/// The token or the NFT of an `item` line.
pub fn thing(item: &Json) -> Thing {
    let (token, text) = (item.get("token"), |json: &Json| json.text().map(str::to_owned));
    Thing {
        number: item.get("nft").get("number").number(),
        token: text(token.get("amount")).zip(text(token.get("name"))),
        issuer: text(item.get("issuer")).unwrap_or_default(),
        price: item.get("price").number().unwrap_or(0),
        private: matches!(item.get("private"), Json::Bool(true)),
    }
}

/// Activity, newest first: the service's `activity`, but for payments the chain dropped and nothing cancelled. A
/// payment to a public address of the wallet's own is a move to public.
pub fn activity(service: &Service) -> Result<Vec<Entry>, Refusal> {
    let given = service.ask("addresses", &[])?;
    let own: Vec<&str> = match given.get("public") {
        Json::List(all) => all.iter().filter_map(|address| address.get("whole").text()).collect(),
        _ => vec![],
    };
    let ok = service.ask("activity", &[("from", Value::Number(0)), ("count", Value::Number(200))])?;
    Ok(entries(&ok, &own))
}

/// The entries of an `activity` answer, `own` the wallet's public addresses.
pub fn entries(ok: &Json, own: &[&str]) -> Vec<Entry> {
    let Json::List(items) = ok.get("items") else { return Vec::new() };
    let entry = |item: &Json| {
        let units = |key| item.get(key).number().unwrap_or(0);
        let became = item.get("did").text().unwrap_or_default();
        let (kind, came) = match item.get("kind").text()? {
            "item" => (did(became), units("got") > 0 || became == "came" && units("amount") == 0),
            "rule" => (ruled(became), units("got") > 0),
            "received" => ("activity.kind.received", true),
            "mined" => ("activity.kind.mined", true),
            "call" if became == "refused" => ("activity.kind.call_refused", false),
            "call" => ("activity.kind.call", units("got") > 0),
            "moved" => ("activity.kind.moved", false),
            "shielded" => ("activity.kind.shielded", false),
            "unshielded" if item.get("to").text().is_some_and(|to| own.contains(&to)) => {
                ("activity.kind.unshielded", false)
            }
            // Unshielded to an address not our own: the private balance paid somebody.
            "sent" | "unshielded" => ("activity.kind.sent", false),
            "sent_public" => ("activity.kind.sent_public", false),
            _ => return None,
        };
        let state = item.get("state").text()?;
        let id = item.get("id").text().unwrap_or_default();
        let cancel = match (state, item.get("cancel")) {
            ("dropped", _) if matches!(item.get("cancelled"), Json::Bool(true)) => Cancel::Done,
            // A second thing of one transaction, `<txid>-1`: the first line cancels it.
            _ if id.contains('-') => Cancel::No,
            ("waiting", Json::Bool(true)) => Cancel::Can,
            ("waiting", Json::Bool(false)) => Cancel::Waits,
            _ => Cancel::No,
        };
        (state != "dropped" || cancel == Cancel::Done).then(|| Entry {
            id: id.to_owned(),
            kind,
            thing: (kind.starts_with("activity.item.") || item.get("issuer").text().is_some()).then(|| thing(item)),
            amount: match kind {
                // A move between the wallet's own pools costs it the fee alone, and so does an NFT given away.
                "activity.kind.moved" => units("fee"),
                _ if units("got") > 0 => units("got"),
                _ if units("amount") == 0 => units("fee"),
                _ => units("amount"),
            },
            came,
            block: item.get("height").number(),
            mined: state == "mined",
            memo: item.get("memo").text().unwrap_or_default().to_owned(),
            relays: relays(item).filter(|_| state == "waiting"),
            cancel,
        })
    };
    let mut entries: Vec<Entry> = items.iter().filter_map(entry).collect();
    // What is in no block yet comes first, wherever the wallet lists it.
    entries.sort_by_key(|entry| entry.block.is_some() || entry.cancel == Cancel::Done);
    entries
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn a_chain_still_read_is_no_fault_of_the_node() {
        let refused = |message: &str| {
            let said = format!(r#"{{"id":1,"error":{{"code":"node","message":"{message}"}}}}"#);
            answer(rpc::parse(&said).expect("JSON")).expect_err("refused").code
        };
        assert_eq!([refused("the chain is not read yet"), refused("no answer")], ["unread", "node"]);
    }

    #[test]
    fn a_new_wallets_birthday_is_the_height_said_or_the_first_block() {
        assert_eq!([born("2472\n"), born(""), born("usage: wallet")], [Some(2_472), Some(0), None]);
    }

    /// Whether words are this wallet's, live, in `NULL0Z_LIVE`, a folder with `peers` alone: a wallet is made there, its
    /// words are told from another's once it has a store, open or locked, and by a service started to ask.
    #[test]
    #[ignore = "makes a wallet in the folder; NULL0Z_LIVE, NULL0Z_PASS, the wallet beside the test"]
    fn words_live() {
        let folder = PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        let made = || Secret(run(&["new"], None).expect("words").trim().to_owned());
        let (words, another) = (made(), made());
        let service = Service::start(&folder, None).expect("the service");
        let fields = [("words", Value::Text(&words.0)), ("passphrase", Value::Text(&passphrase.0))];
        service.ask("restore", &fields).expect("restored");
        let until = Instant::now() + Duration::from_secs(300);
        while !folder.join("store").exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(folder.join("store").exists(), "a store");
        let told = |kept: Option<&Service>| (others(&folder, kept, &words), others(&folder, kept, &another));
        assert_eq!(told(Some(&service)), (false, true), "open");
        service.ask("lock", &[]).expect("locked");
        assert_eq!(told(Some(&service)), (false, true), "locked");
        service.stop();
        assert_eq!(told(None), (false, true), "asked of a service of its own");
    }

    /// The calls of the wallet's release after 11, live, on a copy of a wallet's folder: it lists them while locked,
    /// New address moves what Receive shows and not what a move pays, and it turns to this computer's node.
    #[test]
    #[ignore = "gives an address out in the folder; NULL0Z_LIVE, NULL0Z_PASS, the wallet beside the test"]
    fn calls_live() {
        let folder = PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let known = calls_at(&folder);
        for call in ["change-passphrase", "restore", "new-address", "request", "touch", "use-node"] {
            assert!(known.iter().any(|known| known == call), "{call}");
        }
        let service = Service::start(&folder, None).expect("the service");
        let passphrase = Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        service.ask("unlock", &[("passphrase", Value::Text(&passphrase.0))]).expect("unlocked");
        service.ask("touch", &[]).expect("touched");
        let before = first(&service).expect("the first");
        let given = new_address(&service).expect("a new address");
        assert_eq!(newest(&service).expect("the newest"), given);
        assert_eq!(first(&service).expect("the first"), before);
        assert!(given != before && !given.0.is_empty() && !given.1.is_empty());
        assert!(!service.reads_own(18556));
        use_node(&service, 18556).expect("turned");
        assert!(service.reads_own(18556) && !service.reads_own(18555));
        // Only the wallet of the release after 12 takes a node with its name.
        if leave_node(&service).is_ok() {
            assert!(!service.reads_own(18556));
            println!("turned back");
        }
        service.stop();
        assert!(service.left());
    }

    /// A node put first is listed once, the others after it as they were, whether or not it was among them.
    #[test]
    fn a_node_put_first_is_listed_once() {
        assert_eq!(ahead("a:1=x,b:2=y", "127.0.0.1:3"), "127.0.0.1:3,a:1=x,b:2=y");
        assert_eq!(ahead("127.0.0.1:3,a:1=x", "a:1=x"), "a:1=x,127.0.0.1:3");
    }

    /// The newest address is the one `given` names; a wallet that does not name one shows the first.
    #[test]
    fn the_address_given_last_is_the_newest() {
        let ok = r#"{"private":[{"whole":"a"},{"whole":"b"}],"public":[{"whole":"c"},{"whole":"d"}],"given":1}"#;
        let ok = rpc::parse(ok).expect("an answer");
        assert_eq!((pair(&ok, 0).0, pair(&ok, 1)), ("a".to_owned(), ("b".to_owned(), "d".to_owned())));
    }

    #[test]
    fn no_refusal_names_the_wallet_program_s_commands() {
        let said = plain(
            "too little in the newest pool: 26.55002 NLZ waits to move from the pool before, one note \
             at a time over the coming hours. `wallet move <store> <node> now` moves it at once"
                .to_owned(),
        );
        assert!(!said.contains('`') && !said.contains("wallet move"), "{said}");
        assert_eq!(plain("too little".to_owned()), "too little");
    }

    #[test]
    fn a_missing_program_is_named_with_what_to_do() {
        let said = beside("no-such-program").expect_err("missing");
        assert!(said.contains("no-such-program") && said.contains("Unpack the whole zip"), "{said}");
    }

    #[test]
    fn a_payment_arriving_carries_the_relays_word() {
        let read = |text: &str| arriving(&rpc::parse(text).expect("JSON"));
        let list = read(
            r#"{"event":"arriving","arriving":[
            {"txid":"ab","amount":50000000,"signed":3,"relays":4,"confirmed":true,"sent":false},
            {"txid":"ef","amount":70000000,"signed":1,"relays":4,"confirmed":false,"sent":true},{"txid":"cd","signed":1}]}"#,
        );
        let list = list.expect("a list");
        assert_eq!(list.len(), 2, "one without an amount is left out");
        assert_eq!((list[1].id.as_str(), list[1].came), ("ef", false));
        assert_eq!(list[0].relays, Some(Relays { signed: 3, of: 4, confirmed: true }));
        assert_eq!((list[0].amount, list[0].came, list[0].block), (50_000_000, true, None));
        assert!(list[0].to_public() && !list[1].to_public());
        assert_eq!(read(r#"{"private":1}"#), None, "an older wallet's balance");
        assert_eq!(read(r#"{"arriving":[]}"#), Some(vec![]));
    }

    #[test]
    fn activity_is_read_from_the_services_answer() {
        let ok = rpc::parse(
            r#"{"items":[
            {"kind":"sent","id":"ab","amount":250000000,"fee":1000,"height":null,"memo":"","state":"waiting","to":"9f2c"},
            {"kind":"unshielded","id":"cd","amount":50000000,"fee":1000,"height":40,"memo":"","state":"mined","to":"tnlz1home"},
            {"kind":"sent","id":"ef","amount":300000000,"fee":1000,"height":10,"memo":"","state":"dropped","to":"9f2c"},
            {"kind":"sent_public","id":"9a","amount":60000000,"fee":500,"height":null,"memo":"","state":"waiting","to":"tnlz1shop","cancel":true},
            {"kind":"sent_public","id":"9b","amount":60000001,"fee":500,"height":null,"memo":"","state":"waiting","to":"tnlz1shop","cancel":false},
            {"kind":"mined","id":"reward-35","amount":2327500000,"fee":0,"height":35,"memo":"","state":"waiting","ripens_at":56},
            {"kind":"received","id":"12","amount":100000000,"fee":0,"height":31,"memo":"Rent, December","state":"mined"},
            {"kind":"sent_public","id":"56","amount":700000000,"fee":1000,"height":29,"memo":"","state":"mined","to":"tnlz1shop"},
            {"kind":"sent_public","id":"9c","amount":60000002,"fee":500,"height":null,"memo":"","state":"dropped","to":"tnlz1shop","cancelled":true},
            {"kind":"sent_public","id":"9e","amount":60000004,"fee":500,"height":null,"memo":"","state":"dropped","to":"tnlz1shop"},
            {"kind":"shielded","id":"9d","amount":60000003,"fee":500,"height":null,"memo":"","state":"dropped"},
            {"kind":"received","id":"78:1","amount":200000000,"fee":0,"height":28,"memo":"","state":"mined"},
            {"kind":"moved","id":"34","amount":99999000,"fee":1000,"height":30,"memo":"","state":"mined"},
            {"kind":"unshielded","id":"36","amount":800000000,"fee":1000,"height":27,"memo":"","state":"mined","to":"tnlz1shop"}]}"#,
        )
        .expect("JSON");
        let entries = entries(&ok, &["tnlz1first", "tnlz1home"]);
        let shown: Vec<_> = entries.iter().map(|entry| (entry.kind, entry.amount, entry.block, entry.mined)).collect();
        assert_eq!(
            shown,
            [
                ("activity.kind.sent", 250_000_000, None, false),
                ("activity.kind.sent_public", 60_000_000, None, false),
                ("activity.kind.sent_public", 60_000_001, None, false),
                ("activity.kind.unshielded", 50_000_000, Some(40), true),
                ("activity.kind.mined", 2_327_500_000, Some(35), false),
                ("activity.kind.received", 100_000_000, Some(31), true),
                ("activity.kind.sent_public", 700_000_000, Some(29), true),
                ("activity.kind.sent_public", 60_000_002, None, false),
                ("activity.kind.received", 200_000_000, Some(28), true),
                ("activity.kind.moved", 1_000, Some(30), true),
                ("activity.kind.sent", 800_000_000, Some(27), true),
            ]
        );
        let cancel: Vec<Cancel> = entries.iter().map(|entry| entry.cancel).filter(|is| *is != Cancel::No).collect();
        assert_eq!(cancel, [Cancel::Can, Cancel::Waits, Cancel::Done], "one that nothing cancelled is left out");
        assert_eq!(entries[5].memo, "Rent, December");
        let public: Vec<_> = entries.iter().map(Entry::to_public).collect();
        assert_eq!(
            public,
            [false, false, false, false, false, false, false, false, true, false, false],
            "which of them came to the public balance"
        );
    }

    #[test]
    fn a_call_to_a_contract_has_a_line() {
        let ok = rpc::parse(
            r#"{"items":[
            {"kind":"call","did":"called","id":"ab","amount":250000000,"got":0,"fee":5000,"price":0,"height":40,"memo":"","state":"mined","with":"tnlz1c"},
            {"kind":"call","did":"called","id":"cd","amount":0,"got":70000000,"fee":5000,"price":0,"height":41,"memo":"","state":"mined","with":"tnlz1c"},
            {"kind":"call","did":"refused","id":"ef","amount":0,"got":0,"fee":5000,"price":0,"height":42,"memo":"","state":"mined","with":"tnlz1c"}]}"#,
        )
        .expect("JSON");
        let entries = entries(&ok, &["tnlz1first", "tnlz1home"]);
        let shown: Vec<_> = entries.iter().map(|entry| (entry.title(), entry.amount, entry.to_public())).collect();
        assert_eq!(
            shown,
            [
                ("Called a contract".to_owned(), 250_000_000, false),
                ("Called a contract".to_owned(), 70_000_000, true),
                ("Refused by a contract".to_owned(), 5_000, false),
            ]
        );
    }

    /// What the wallet lists of private purchases and private contracts.
    pub fn in_private() -> Vec<Entry> {
        let nft = r#""issuer":"tnlz1maker","marks":"","token":null,"object":"88","nft":{"kind":8,"number":412,"card":"","from":""}"#;
        let line = |kind: &str, [amount, got, price]: [u64; 3], rest: &str| {
            format!(
                r#"{{{kind},"private":true,"id":"ab","amount":{amount},"got":{got},"fee":2000,"price":{price},"memo":"","height":40,"state":"mined","with":null{rest}}}"#
            )
        };
        let lines = [
            line(r#""kind":"item","did":"bought""#, [499_970_000, 0, 500_000_000], &format!(",{nft}")),
            line(r#""kind":"item","did":"given""#, [30_000, 0, 0], ""),
            line(r#""kind":"item","did":"back""#, [0, 40_000, 0], &format!(",{nft}")),
            line(r#""kind":"rule","did":"paid_in""#, [250_000_000, 0, 0], ""),
            line(r#""kind":"rule","did":"called""#, [0, 70_000_000, 0], &format!(",{nft}")),
            line(r#""kind":"rule","did":"called""#, [0, 0, 0], ""),
            line(r#""kind":"rule","did":"taken_back""#, [0, 90_000_000, 0], ""),
        ];
        let ok = rpc::parse(&format!(r#"{{"items":[{}]}}"#, lines.join(","))).expect("JSON");
        entries(&ok, &["tnlz1home"])
    }

    /// A private purchase and a private contract say what they are, with what left the private balance or came to it.
    #[test]
    fn what_was_done_in_private_has_a_line_of_its_own() {
        let entries = in_private();
        let shown: Vec<_> = entries.iter().map(|entry| (entry.title(), entry.amount, entry.came)).collect();
        let shown: Vec<_> = shown.iter().map(|(title, amount, came)| (title.as_str(), *amount, *came)).collect();
        assert_eq!(
            shown,
            [
                ("Bought NFT 412", 499_970_000, false),
                ("Sent an NFT", 30_000, false),
                ("Took back NFT 412", 40_000, true),
                ("Paid into a private contract", 250_000_000, false),
                ("Called a private contract", 70_000_000, true),
                ("Called a private contract", 2_000, false),
                ("Took back from a private contract", 90_000_000, true),
            ]
        );
        assert!(!entries.iter().any(Entry::to_public), "all of it in the private balance");
        assert_eq!(entries[4].thing.as_ref().and_then(|thing| thing.number), Some(412), "what the contract gave");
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
        let person = |to: &str, amount, memo: &str| Payee { to: to.to_owned(), amount, memo: memo.to_owned() };
        let mut line = String::new();
        listed(&mut line, &[person("a", 5, "two \"words\"\nand a line"), person("b", 7, "")]);
        let read = rpc::parse(&line).expect("JSON");
        let Json::List(people) = &read else { panic!("a list") };
        let read: Vec<_> = people.iter().map(|one| (one.get("to").text(), one.get("amount").number())).collect();
        assert_eq!(read, [(Some("a"), Some(5)), (Some("b"), Some(7))]);
        assert_eq!(people[0].get("memo").text(), Some("two \"words\"\nand a line"));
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
