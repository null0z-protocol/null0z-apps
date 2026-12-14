//! Run a node (the coin's design/usability.md, "Separate programs underneath"): the coin's `node` program, beside
//! this one, started as `start` starts it, on the same folder and setting files (`run`, `port`, `relay`, `listed`,
//! `threads`, `fast`, `rewards`), its log written to `node.log`, begun afresh at each start; and what that log
//! says of it.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// What a miner of this computer earns a block before the first halving: the subsidy, 25 NLZ, less the treasury's
/// 6.9% (`money::reward`).
pub const REWARD: u64 = 2_327_500_000;

/// The port this computer's node listens on: the one `start` last used (its file `port`), else 18444.
pub fn port(folder: &Path) -> u16 {
    fs::read_to_string(folder.join("port")).ok().and_then(|port| port.trim().parse().ok()).unwrap_or(18444)
}

/// Starts the node, mining if `mine`, below normal priority and with no window, and records Run a node's choice
/// in `run` so `start` and the next run of the app start the same.
pub fn start(folder: &Path, mine: bool) -> Result<Child, String> {
    let file = |name: &str| folder.join(name);
    let beside = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("node");
    let mut node = Command::new(beside.with_extension(std::env::consts::EXE_EXTENSION));
    node.arg(file("chain")).arg(format!("0.0.0.0:{}", port(folder)));
    let relay = fs::read_to_string(file("relay")).unwrap_or_default();
    match relay.split_whitespace().next() {
        Some(place) => node.args(["--relay", place]),
        None if !file("listed").exists() => node.arg("--unlisted"),
        None => &mut node,
    };
    if mine {
        let rewards = Some(file("rewards")).filter(|rewards| rewards.exists());
        node.arg("--mine").arg(rewards.unwrap_or_else(|| file("address")));
        let threads = fs::read_to_string(file("threads")).ok().and_then(|n| n.trim().parse::<u16>().ok());
        if let Some(threads) = threads.filter(|&n| n > 1) {
            node.args(["--threads", &threads.to_string()]);
        }
        node.args(file("fast").exists().then_some("--fast"));
    }
    node.args(fs::read_to_string(file("peers")).unwrap_or_default().split_whitespace());
    // A log begun afresh: the last run's height and peers are not this one's, and the node is silent while it
    // reads its chain.
    let log = fs::File::create(file("node.log")).map_err(|e| e.to_string())?;
    node.stdin(Stdio::null()).stdout(log).stderr(Stdio::null());
    // Below normal priority, as `start` runs it, and no console window of its own.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut node, 0x4000 | 0x0800_0000);
    let child = node.spawn().map_err(|e| e.to_string())?;
    fs::write(file("run"), if mine { "miner" } else { "node" }).map_err(|e| e.to_string())?;
    Ok(child)
}

/// Stops the node and records that Run a node is off.
pub fn stop(folder: &Path, node: &mut Child) -> Result<(), String> {
    node.kill().and_then(|()| node.wait()).map_err(|e| e.to_string())?;
    fs::write(folder.join("run"), "off").map_err(|e| e.to_string())
}

/// What the node's log says last: its height and peers (the line `chain height <h>, ..., <p> peers`), its hash
/// rate over the last minute (`miner speed 10s/60s/15m <a> <b> <c> H/s, ...`), and the blocks it found.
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
}

/// Reads `log`, a node's output.
pub fn seen(log: &str) -> Seen {
    let mut seen = Seen::default();
    for line in log.lines() {
        if let Some(rest) = line.split_once("chain  height ").map(|(_, rest)| rest) {
            seen.height = rest.split(',').next().and_then(|height| height.trim().parse().ok());
            seen.peers = rest.rsplit(", ").next().and_then(|peers| peers.split_whitespace().next()?.parse().ok());
        } else if let Some(rest) = line.split_once("speed 10s/60s/15m ").map(|(_, rest)| rest) {
            seen.rate = rest.split_whitespace().nth(1).and_then(|rate| rate.parse().ok());
            // The miner's own count, since the node started, which outlasts the part of the log read.
            let found = rest.rsplit(", ").next().and_then(|found| found.split_whitespace().next()?.parse().ok());
            seen.found = seen.found.max(found.unwrap_or(0));
        } else if line.contains("found block ") {
            seen.found += 1;
        }
    }
    seen
}

/// The end of the node's log, enough for its last status lines.
pub fn tail(folder: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let mut text = Vec::new();
    if let Ok(mut log) = fs::File::open(folder.join("node.log")) {
        let len = log.metadata().map_or(0, |meta| meta.len());
        let _ = log.seek(SeekFrom::Start(len.saturating_sub(64 * 1024)));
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
        assert_eq!(seen(log), Seen { height: Some(24), peers: Some(3), rate: Some(588), found: 2 });
    }
}
