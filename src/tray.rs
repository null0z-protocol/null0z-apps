//! The app's icon in the notification area: closing the window leaves the app there with its node still running; a
//! click on the icon shows the window again, and its menu opens it or quits. The icon comes back by itself when
//! Explorer restarts (`tray-icon` listens for `TaskbarCreated`). One copy of the app runs on a folder: a second start
//! shows the first one's window and ends. Windows alone has the icon; elsewhere closing the window quits.

use crate::site;
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// What a person asked of the app from outside its window.
#[derive(Clone, Debug)]
pub enum Asked {
    /// Show the window: the icon clicked, Open chosen, or the app started again.
    Open,
    /// Show the window and what this site's link asks: the app started by it, or started again by it.
    Link(String),
    /// Stop the node and end the app.
    Quit,
}

/// The one copy of the app on its folder: the folder's lock, and where a second start calls it.
pub struct Alone {
    _lock: Option<fs::File>,
    called: Option<TcpListener>,
}

/// The one copy of the app on `folder`, or `None` once the copy that holds it was told to show its window and handed
/// `link`, the site's that started this one, if one did. A copy holds the file `app` while it runs (the system lets it
/// go when the program ends, however it ends) and listens on this computer alone at the port in `app-port`.
pub fn alone(folder: &Path, link: Option<&str>) -> Option<Alone> {
    let _ = fs::create_dir_all(folder);
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(folder.join("app")).ok();
    if let Some(lock) = &lock
        && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock))
    {
        let port = fs::read_to_string(folder.join("app-port")).ok()?.trim().parse().ok()?;
        let running = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2));
        let _ = running.and_then(|mut running| running.write_all(link.unwrap_or_default().as_bytes()));
        return None;
    }
    let called = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
    if let Some(at) = called.as_ref().and_then(|called| called.local_addr().ok()) {
        let _ = fs::write(folder.join("app-port"), at.port().to_string());
    }
    Some(Alone { _lock: lock, called })
}

/// What a second start said to the running copy: a site's link, or nothing but to show its window. It has `within` to
/// say it whole: the next one waits until it is heard.
fn said(mut second: TcpStream, within: Duration) -> Asked {
    let until = Instant::now() + within;
    let (mut link, mut part) = (Vec::new(), [0; 1_024]);
    while link.len() <= site::LONGEST {
        let left = until.saturating_duration_since(Instant::now());
        // No time left is refused here, and ends it.
        if second.set_read_timeout(Some(left)).is_err() {
            return Asked::Open;
        }
        match second.read(&mut part) {
            Ok(0) => return String::from_utf8(link).ok().filter(|l| !l.is_empty()).map_or(Asked::Open, Asked::Link),
            Ok(read) => link.extend(&part[..read]),
            Err(_) => return Asked::Open,
        }
    }
    Asked::Open
}

/// The icon, where there is one, and what is asked of the app from outside its window, heard one at a time.
pub struct Tray {
    heard: Arc<Mutex<mpsc::Receiver<Asked>>>,
    /// Whether closing the window leaves the app in the notification area.
    pub hides: bool,
    #[cfg(windows)]
    _icon: Option<tray_icon::TrayIcon>,
    _alone: Alone,
}

impl Tray {
    /// The icon, drawn from `side` by `side` RGBA, with its menu, and the calls of a second start; `link`, the site's
    /// that started this copy, is the first thing asked.
    pub fn new(rgba: &[u8], side: u32, mut alone: Alone, link: Option<String>) -> Self {
        let (tell, heard) = mpsc::channel();
        if let Some(link) = link {
            let _ = tell.send(Asked::Link(link));
        }
        if let Some(called) = alone.called.take() {
            let tell = tell.clone();
            std::thread::spawn(move || {
                for second in called.incoming() {
                    let _ = tell.send(second.map_or(Asked::Open, |second| said(second, Duration::from_secs(1))));
                }
            });
        }
        #[cfg(windows)]
        let icon = icon(rgba, side, tell);
        #[cfg(not(windows))]
        let _ = (rgba, side, tell);
        Self {
            heard: Arc::new(Mutex::new(heard)),
            #[cfg(windows)]
            hides: icon.is_some(),
            #[cfg(not(windows))]
            hides: false,
            #[cfg(windows)]
            _icon: icon,
            _alone: alone,
        }
    }

    /// Waits for the next thing asked: `None` once nothing is left to ask it.
    pub fn heard(&self) -> impl FnOnce() -> Option<Asked> + Send + 'static {
        let heard = Arc::clone(&self.heard);
        move || heard.lock().ok()?.recv().ok()
    }
}

/// The icon in the notification area, its left click and its menu told to `tell`, or none if the shell would not
/// take it.
#[cfg(windows)]
fn icon(rgba: &[u8], side: u32, tell: mpsc::Sender<Asked>) -> Option<tray_icon::TrayIcon> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let word = crate::words::word;
    let (open, quit) = (MenuItem::new(word("tray.open"), true, None), MenuItem::new(word("tray.quit"), true, None));
    let menu = Menu::new();
    menu.append_items(&[&open, &quit]).ok()?;
    let icon = TrayIconBuilder::new()
        .with_icon(Icon::from_rgba(rgba.to_vec(), side, side).ok()?)
        .with_tooltip(word("app.title"))
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()?;
    let told = tell.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            let _ = tell.send(Asked::Open);
        }
    }));
    let (open, quit) = (open.id().clone(), quit.id().clone());
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let asked = [(&open, Asked::Open), (&quit, Asked::Quit)].into_iter().find(|(id, _)| **id == event.id);
        if let Some((_, asked)) = asked {
            let _ = told.send(asked);
        }
    })));
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second start has a moment to say its link whole: one that says it a byte at a time does not hold up the next.
    #[test]
    fn a_second_start_is_heard_for_a_moment_alone() {
        let here = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let at = here.local_addr().expect("its place");
        let said_by = |wait, speaks: fn(TcpStream)| {
            let second = TcpStream::connect(at).expect("reached");
            let speaking = std::thread::spawn(move || speaks(second));
            let (began, heard) = (Instant::now(), said(here.accept().expect("a start").0, wait));
            speaking.join().expect("spoken");
            (heard, began.elapsed() < wait + Duration::from_secs(2))
        };
        let short = Duration::from_millis(300);
        let whole = said_by(Duration::from_secs(5), |mut second| second.write_all(b"nlz:login?one").expect("said"));
        assert!(matches!(whole, (Asked::Link(link), true) if link == "nlz:login?one"));
        let slow = said_by(short, |mut second| {
            // It ends once the app hangs up.
            for _ in 0..100 {
                std::thread::sleep(Duration::from_millis(30));
                if second.write_all(b"n").is_err() {
                    break;
                }
            }
        });
        assert!(matches!(slow, (Asked::Open, true)));
        assert!(matches!(said_by(short, drop), (Asked::Open, true)));
        let long = said_by(short, |mut second| drop(second.write_all(&[b'n'; site::LONGEST + 2_000])));
        assert!(matches!(long, (Asked::Open, true)));
    }
}
