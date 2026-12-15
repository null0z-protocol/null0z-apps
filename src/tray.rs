//! The app's icon in the notification area: closing the window leaves the app there with its node still running; a
//! click on the icon shows the window again, and its menu opens it or quits. The icon comes back by itself when
//! Explorer restarts (`tray-icon` listens for `TaskbarCreated`). One copy of the app runs on a folder: a second start
//! shows the first one's window and ends. Windows alone has the icon; elsewhere closing the window quits.

use std::fs;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// What a person asked of the app from outside its window.
#[derive(Clone, Copy, Debug)]
pub enum Asked {
    /// Show the window: the icon clicked, Open chosen, or the app started again.
    Open,
    /// Stop the node and end the app.
    Quit,
}

/// The one copy of the app on its folder: the folder's lock, and where a second start calls it.
pub struct Alone {
    _lock: Option<fs::File>,
    called: Option<TcpListener>,
}

/// The one copy of the app on `folder`, or `None` once the copy that holds it was told to show its window. A copy
/// holds the file `app` while it runs (the system lets it go when the program ends, however it ends) and listens on
/// this computer alone at the port in `app-port`.
pub fn alone(folder: &Path) -> Option<Alone> {
    let _ = fs::create_dir_all(folder);
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(folder.join("app")).ok();
    if let Some(lock) = &lock
        && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock))
    {
        let port = fs::read_to_string(folder.join("app-port")).ok()?.trim().parse().ok()?;
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2));
        return None;
    }
    let called = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
    if let Some(at) = called.as_ref().and_then(|called| called.local_addr().ok()) {
        let _ = fs::write(folder.join("app-port"), at.port().to_string());
    }
    Some(Alone { _lock: lock, called })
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
    /// The icon, drawn from `side` by `side` RGBA, with its menu, and the calls of a second start.
    pub fn new(rgba: &[u8], side: u32, mut alone: Alone) -> Self {
        let (tell, heard) = mpsc::channel();
        if let Some(called) = alone.called.take() {
            let tell = tell.clone();
            std::thread::spawn(move || {
                for _ in called.incoming() {
                    let _ = tell.send(Asked::Open);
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
