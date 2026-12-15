//! The private network (the coin's docs/network.md): the coin's NLZ Router, `nlz-router`, beside this program, started
//! with `--browser`, so that once it is connected it opens a browser of its own set to use it; and what it prints of
//! itself.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};

/// Where its proxy listens unless told otherwise (the router's `settings::SOCKS`).
pub const PROXY: &str = "127.0.0.1:9055";

/// What NLZ Router says of itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Where its SOCKS5 proxy listens.
    Proxy(String),
    /// Connected: the exit relay's name.
    Exit(String),
    /// The browser it opened, or why it opened none.
    Browser(Result<String, String>),
    /// It stopped.
    Ended,
}

/// What it says, taken one at a time.
pub type Heard = Arc<Mutex<mpsc::Receiver<Said>>>;

/// Starts NLZ Router with no window of its own, and a thread that reads what it prints.
pub fn start() -> Result<(Child, Heard), String> {
    let beside = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("nlz-router");
    let mut router = Command::new(beside.with_extension(std::env::consts::EXE_EXTENSION));
    router.arg("--browser").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut router, 0x0800_0000);
    let mut child = router.spawn().map_err(|e| e.to_string())?;
    let output = child.stdout.take().ok_or_else(|| "no output".to_owned())?;
    let (tell, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut pointed = false;
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Some(said) = said(&line, &mut pointed) {
                let _ = tell.send(said);
            }
        }
        let _ = tell.send(Said::Ended);
    });
    Ok((child, Arc::new(Mutex::new(heard))))
}

/// The next thing it says, waiting for it; `Ended` once it has stopped.
pub fn next(heard: &Heard) -> Said {
    heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner).recv().unwrap_or(Said::Ended)
}

/// What a line of its output says, if anything here reads it: the proxy is the line after `Point your browser at
/// this SOCKS5 proxy:`, which `pointed` remembers. It says that only where it opened no browser; that it is connected,
/// with its exit, it always says.
fn said(line: &str, pointed: &mut bool) -> Option<Said> {
    if std::mem::take(pointed) {
        return Some(Said::Proxy(line.trim().to_owned()));
    }
    if line.starts_with("Point your browser at this SOCKS5 proxy:") {
        *pointed = true;
        return None;
    }
    if let Some(exit) = line.strip_prefix("Connected. The exit is ") {
        return Some(Said::Exit(exit.trim_end_matches('.').to_owned()));
    }
    if let Some(browser) = line.strip_prefix("browser: ") {
        return Some(Said::Browser(Ok(browser.to_owned())));
    }
    line.strip_prefix("no-browser: ").map(|why| Said::Browser(Err(why.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_output_says_the_proxy_the_exit_and_the_browser() {
        let output = "\nConnected. The exit is e1184c9a.\n\nbrowser: chrome\nOpened Chrome in a profile of its own, set to \
                      use NLZ Router:\n  C:\\nlz-router\\browser-chrome\n\nTo stop, press Ctrl+C.\n\
                      \nConnected. The exit is e1184c9a.\n\nno-browser: no Chrome, Edge or Firefox was found\n\
                      No browser was opened.\n\nPoint your browser at this SOCKS5 proxy:\n  127.0.0.1:9055\n\
                      Turn on the browser's setting that sends name lookups through the proxy.\n\nTo stop, press Ctrl+C.\n";
        let mut pointed = false;
        let heard: Vec<Said> = output.lines().filter_map(|line| said(line, &mut pointed)).collect();
        assert_eq!(
            heard,
            [
                Said::Exit("e1184c9a".to_owned()),
                Said::Browser(Ok("chrome".to_owned())),
                Said::Exit("e1184c9a".to_owned()),
                Said::Browser(Err("no Chrome, Edge or Firefox was found".to_owned())),
                Said::Proxy("127.0.0.1:9055".to_owned()),
            ]
        );
    }
}
