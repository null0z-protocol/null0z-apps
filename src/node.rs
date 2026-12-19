//! Run a node: the coin's `node` program, beside this one, started as `start` starts it, on the same folder and setting
//! files (`run`, `port`, `relay`, `listed`, `threads`, `fast`, `rewards`), its log written to `node.log`, begun afresh
//! at each start; and what that log says of it.

use std::ffi::OsStr;
use std::fs;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// What a miner of this computer earns a block before the first halving: the subsidy, 25 NLZ, less the treasury's
/// 6.9% and the relays' 6.9% (`money::reward`).
pub const REWARD: u64 = 2_155_000_000;

/// The port this computer's node listens on: the one `start` last used (its file `port`), else the public test
/// network's, 18445, as `start-public` uses.
pub fn port(folder: &Path) -> u16 {
    fs::read_to_string(folder.join("port")).ok().and_then(|port| port.trim().parse().ok()).unwrap_or(18445)
}

/// The first of `port` and the fifteen after it that no program here holds, so a second node on this computer
/// (`start-public`, say) does not stop this one; `None` if all are taken. An unlisted node holds its port on this
/// computer's own address alone, which Windows does not count against the address of every network, so both are tried.
pub fn free(port: u16) -> Option<u16> {
    (port..port.saturating_add(16)).find(|&port| {
        [Ipv4Addr::UNSPECIFIED, Ipv4Addr::LOCALHOST].into_iter().all(|ip| TcpListener::bind((ip, port)).is_ok())
    })
}

/// Starts the node, mining if `mine`, below normal priority and with no window, and records Run a node's choice
/// in `run` so `start` and the next run of the app start the same. Gives the node and the port it listens on,
/// the next free one if `port`'s is taken.
pub fn start(folder: &Path, mine: bool) -> Result<(Child, u16), String> {
    let file = |name: &str| folder.join(name);
    let asked = port(folder);
    let port = free(asked).ok_or_else(|| crate::words::said("node.taken", &[("port", &asked.to_string())]))?;
    let program = crate::wallet::beside("node")?;
    let held = ends_with_input(&program);
    let mut node = Command::new(program);
    node.arg(file("chain")).arg(format!("0.0.0.0:{port}"));
    node.args(held.then_some("--until-input-ends"));
    let relay = fs::read_to_string(file("relay")).unwrap_or_default();
    match relay.split_whitespace().next() {
        Some(place) => node.args(["--relay", place]),
        None if !file("listed").exists() => node.arg("--unlisted"),
        None => &mut node,
    };
    if mine {
        let rewards = Some(file("rewards")).filter(|rewards| rewards.exists());
        node.arg("--mine").arg(rewards.unwrap_or_else(|| file("address")));
        if threads(folder) > 1 {
            node.args(["--threads", &threads(folder).to_string()]);
        }
        node.args(file("fast").exists().then_some("--fast"));
    }
    node.args(fs::read_to_string(file("peers")).unwrap_or_default().split_whitespace());
    // A log begun afresh: the last run's height and peers are not this one's, and the node is silent while it
    // reads its chain.
    let log = fs::File::create(file("node.log")).map_err(|e| e.to_string())?;
    // Its errors too, so a node that ended by itself leaves there why.
    let errors = log.try_clone().map_err(|e| e.to_string())?;
    node.stdin(if held { Stdio::piped() } else { Stdio::null() }).stdout(log).stderr(errors);
    // Below normal priority, as `start` runs it, and no console window of its own.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut node, 0x4000 | 0x0800_0000);
    let child = node.spawn().map_err(|e| e.to_string())?;
    fs::write(file("run"), if mine { "miner" } else { "node" }).map_err(|e| e.to_string())?;
    Ok((child, port))
}

/// The name of this folder's node, which a relay is registered by, as `node --name` prints it.
pub fn name(folder: &Path) -> Option<String> {
    asked(&[OsStr::new("--name"), folder.join("chain").as_os_str()]).ok()
}

/// The relay's word that `owner`, a public address of this wallet's, may hold its bond, as `node --word` prints it:
/// made just before the bond is posted, since it lasts six days.
pub fn word(folder: &Path, owner: &str) -> Result<String, String> {
    asked(&[OsStr::new("--word"), folder.join("chain").as_os_str(), OsStr::new(owner)])
}

/// What the node program prints given `args`, with no window; what it says is wrong if it fails.
fn asked(args: &[&OsStr]) -> Result<String, String> {
    let mut asked = Command::new(crate::wallet::beside("node")?);
    asked.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut asked, 0x0800_0000);
    let said = asked.output().map_err(|e| e.to_string())?;
    if !said.status.success() {
        return Err(String::from_utf8_lossy(&said.stderr).trim().to_owned());
    }
    String::from_utf8(said.stdout).map(|said| said.trim().to_owned()).map_err(|e| e.to_string())
}

/// Makes this computer's node a relay at `place` from its next start (`None`: no longer one).
pub fn relay(folder: &Path, place: Option<&str>) -> Result<(), String> {
    let file = folder.join("relay");
    match place {
        Some(place) => fs::write(file, place),
        None => {
            fs::remove_file(file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        }
    }
    .map_err(|e| e.to_string())
}

/// The place this computer's node is a relay at, if it is one.
pub fn relays(folder: &Path) -> Option<String> {
    let relay = fs::read_to_string(folder.join("relay")).ok()?;
    relay.split_whitespace().next().map(str::to_owned)
}

/// Records that Run a node is off.
pub fn off(folder: &Path) -> Result<(), String> {
    fs::write(folder.join("run"), "off").map_err(|e| e.to_string())
}

/// Ends the node: a node started with `--until-input-ends` is told by its input closing, saves its chain and ends
/// (about a second; up to a minute is waited on a large chain), then ended outright, as Ctrl+C would; one that cannot
/// be told is ended outright at once.
pub fn end(node: &mut Child) {
    if node.stdin.take().is_some() {
        let until = Instant::now() + Duration::from_secs(60);
        while Instant::now() < until && matches!(node.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let _ = node.kill();
    let _ = node.wait();
}

/// Whether the node `program` stops cleanly when its input closes (`--until-input-ends`): its usage, which it says
/// when given nothing, names it. A node from before the flag would take it for a peer.
fn ends_with_input(program: &Path) -> bool {
    let mut asked = Command::new(program);
    asked.stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut asked, 0x0800_0000);
    asked
        .output()
        .is_ok_and(|said| [said.stdout, said.stderr].concat().windows(18).any(|word| word == b"--until-input-ends"))
}

/// What the node's log says: its height and peers (the line `chain height <h>, ..., <p> peers`), its hash rate over
/// the last minute (`miner speed 10s/60s/15m <a> <b> <c> H/s, ...`), the blocks it found, and when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// The chain's height.
    pub height: Option<u64>,
    /// The nodes linked to it.
    pub peers: Option<u64>,
    /// Hashes a second over the last minute.
    pub rate: Option<u64>,
    /// Blocks it found, in this log.
    pub found: u64,
    /// The rate at each minute of the last hour, oldest first.
    pub rates: Vec<u64>,
    /// The seconds this computer takes to find a block alone, at its rate.
    pub alone: Option<u64>,
    /// The time of day the log began, `07:15`.
    pub since: Option<String>,
    /// The time of day it last found a block.
    pub last: Option<String>,
    /// The latest blocks, newest first: the height, the time of day the node had it, and whether it found it.
    pub blocks: Vec<(u64, String, bool)>,
}

/// Reads `log`, a node's output, each line `[hh:mm:ss] part  text`.
pub fn seen(log: &str) -> Seen {
    let mut seen = Seen::default();
    for line in log.lines() {
        let time = line.strip_prefix('[').and_then(|line| line.get(..5)).unwrap_or_default();
        if seen.since.is_none() && !time.is_empty() {
            seen.since = Some(time.to_owned());
        }
        if let Some(rest) = line.split_once("chain  height ").map(|(_, rest)| rest) {
            seen.height = rest.split(',').next().and_then(|height| height.trim().parse().ok());
            seen.peers = rest.rsplit(", ").next().and_then(|peers| peers.split_whitespace().next()?.parse().ok());
            let alone = rest.split_once("(about ").and_then(|(_, alone)| alone.split_whitespace().next()?.parse().ok());
            seen.alone = alone.or(seen.alone);
            // The line's height is the next block's: the last one made is the one before. Blocks that came together
            // are told in one line, which names the last alone.
            if let Some(block) = seen.height.and_then(|height| height.checked_sub(1)) {
                let oldest = seen.blocks.iter().map(|(known, ..)| *known).min().unwrap_or(block);
                for came in oldest.max(block.saturating_sub(3))..=block {
                    if seen.blocks.iter().all(|(known, ..)| *known != came) {
                        seen.blocks.push((came, time.to_owned(), false));
                    }
                }
            }
        } else if let Some(rest) = line.split_once("speed 10s/60s/15m ").map(|(_, rest)| rest) {
            seen.rate = rest.split_whitespace().nth(1).and_then(|rate| rate.parse().ok());
            seen.rates.extend(seen.rate);
            // The miner's own count, since the node started, which outlasts the part of the log read.
            let found = rest.rsplit(", ").next().and_then(|found| found.split_whitespace().next()?.parse().ok());
            seen.found = seen.found.max(found.unwrap_or(0));
        } else if let Some(rest) = line.split_once("found block ").map(|(_, rest)| rest) {
            seen.found += 1;
            seen.last = Some(time.to_owned());
            let block = rest.split(',').next().and_then(|block| block.trim().parse::<u64>().ok());
            match seen.blocks.iter_mut().find(|(known, ..)| Some(*known) == block) {
                Some(known) => known.2 = true,
                None => seen.blocks.extend(block.map(|block| (block, time.to_owned(), true))),
            }
        }
    }
    seen.blocks.sort_by_key(|block| std::cmp::Reverse(block.0));
    seen.blocks.truncate(4);
    let hour = seen.rates.len().saturating_sub(60);
    seen.rates.drain(..hour);
    seen
}

/// The samples an hour holds: the node writes one every ten seconds.
const HOUR: usize = 360;

/// The miner's rate over each ten seconds, as the node writes it to the file `rate` of its directory (`chain`): read
/// as it comes, so the chart moves with each sample rather than with the log's minute.
#[derive(Debug)]
pub struct Rates {
    /// Hashes a second, the last hour's, oldest first.
    pub samples: Vec<u64>,
    /// When the file was written for the last sample, or when this run began: one written before is an older run's.
    written: SystemTime,
}

impl Default for Rates {
    /// No samples yet, and none from a file written before now.
    fn default() -> Self {
        Self { samples: Vec::new(), written: SystemTime::now() }
    }
}

impl Rates {
    /// The rate the node wrote in `folder` since the last sample, if it has: the file is rewritten every ten
    /// seconds, so a write is a sample and the app's own polling adds none.
    pub fn read(&mut self, folder: &Path) {
        let file = folder.join("chain").join("rate");
        let Ok(written) = fs::metadata(&file).and_then(|meta| meta.modified()) else { return };
        let rate = fs::read_to_string(&file).ok().and_then(|rate| rate.trim().parse().ok());
        if let Some(rate) = rate.filter(|_| written > self.written) {
            self.written = written;
            self.samples.push(rate);
            let over = self.samples.len().saturating_sub(HOUR);
            self.samples.drain(..over);
        }
    }
}

/// How many threads mine, from the file `threads`: one unless it says more.
pub fn threads(folder: &Path) -> u16 {
    fs::read_to_string(folder.join("threads")).ok().and_then(|n| n.trim().parse().ok()).unwrap_or(1).max(1)
}

/// The end of the node's log, enough for its last status lines, under the time on its first line, which says since
/// when the node runs.
pub fn tail(folder: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let mut text = Vec::new();
    if let Ok(mut log) = fs::File::open(folder.join("node.log")) {
        let len = log.metadata().map_or(0, |meta| meta.len());
        let from = len.saturating_sub(64 * 1024);
        if from > 0 {
            let _ = log.by_ref().take(10).read_to_end(&mut text);
            text.push(b'\n');
        }
        let _ = log.seek(SeekFrom::Start(from));
        let _ = log.read_to_end(&mut text);
    }
    String::from_utf8_lossy(&text).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_says_height_peers_rate_and_blocks_found() {
        let log = "[23:46:38] block  found block 23, the reward to this wallet (23 since the start)\n\
                   [23:46:39] chain  height 24, difficulty 36 (about 0 s a block alone), 0 tx waiting, 3 peers\n\
                   [23:46:41] block  found block 25, the reward to this wallet (25 since the start)\n\
                   [23:47:00] miner  speed 10s/60s/15m 590 588 560 H/s, max 610 H/s, 2 blocks found\n";
        let read = seen(log);
        assert_eq!((read.height, read.peers, read.rate, read.found), (Some(24), Some(3), Some(588), 2));
        assert_eq!((read.rates, read.alone), (vec![588], Some(0)));
        assert_eq!((read.since.as_deref(), read.last.as_deref()), (Some("23:46"), Some("23:46")));
        let at = |time: &str| time.to_owned();
        assert_eq!(read.blocks, [(25, at("23:46"), true), (23, at("23:46"), true)]);
        let read = seen(&format!("{log}[23:48:02] chain  height 28, 3 peers\n"));
        let known = [(27, "23:48", false), (26, "23:48", false), (25, "23:46", true), (24, "23:48", false)];
        assert_eq!(read.blocks, known.map(|(block, time, own)| (block, at(time), own)));
    }

    #[test]
    fn each_write_of_the_rate_is_one_sample_and_an_hour_is_kept() {
        let folder = std::env::temp_dir().join(format!("null0z-rate-{}", std::process::id()));
        fs::create_dir_all(folder.join("chain")).unwrap();
        let file = folder.join("chain").join("rate");
        let write = |rate: &str, after: u64| {
            fs::write(&file, rate).unwrap();
            let at = SystemTime::now() + Duration::from_secs(after);
            fs::File::options().write(true).open(&file).unwrap().set_modified(at).unwrap();
        };
        // A file an older run left is not read.
        write("700", 0);
        fs::File::options().write(true).open(&file).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        let mut rates = Rates::default();
        rates.read(&folder);
        assert_eq!(rates.samples, [0; 0]);
        // The first ten seconds' 0 is a sample; read again unwritten, nothing is added; a line's end is no matter.
        write("0", 10);
        rates.read(&folder);
        rates.read(&folder);
        write("588\n", 20);
        rates.read(&folder);
        assert_eq!(rates.samples, [0, 588]);
        for at in 0..HOUR as u64 {
            write(&at.to_string(), 30 + at * 10);
            rates.read(&folder);
        }
        assert_eq!((rates.samples.len(), rates.samples[0], rates.samples.last()), (HOUR, 0, Some(&359)));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_port_taken_moves_to_the_next_free_one() {
        let held = TcpListener::bind(("0.0.0.0", 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert!(free(port).is_some_and(|free| free > port && free < port + 16));
    }

    #[test]
    fn a_port_an_unlisted_node_holds_is_taken_too() {
        let held = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert!(free(port).is_some_and(|free| free > port && free < port + 16));
    }
}
