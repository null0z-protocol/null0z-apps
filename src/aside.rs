//! Another wallet on this computer. The wallet's service sets the wallet here aside whole, in a folder of its own
//! (`aside`), and brings one back (`back`); the app's files that are that wallet's go with it. Nothing is deleted
//! but a passphrase a test build kept, and two wallets' files never lie in one folder.

use crate::wallet::{self, Service, Value};
use crate::{App, Message, Screen, icon, off, relay, style, word};
use iced::widget::{Column, button, column, container, row, space, text};
use iced::{Element, Length, Task};
use std::fs;
use std::path::Path;
use std::sync::Arc;

/// The app's files that are one wallet's: where its node's mining pays, and its relay. How the app looks, when it
/// locks and how many threads mine are the computer's, and stay.
const OWN: [&str; 3] = ["address", "rewards", "relay"];

/// The wallets set aside, newest first, each with the seconds since 1970 it was set aside at: none from a wallet
/// program too old to say.
fn asides(service: &Service) -> Vec<(String, u64)> {
    let Ok(ok) = service.ask("asides", &[]) else { return Vec::new() };
    let rpc::Json::List(asides) = ok.get("asides") else { return Vec::new() };
    let one = |aside: &rpc::Json| Some((aside.get("name").text()?.to_owned(), aside.get("time").number()?));
    asides.iter().rev().filter_map(one).collect()
}

/// The day and the minute `seconds` after 1 January 1970, as "19 December 2026, 14:02 UTC": two wallets set aside
/// on one day are told apart.
fn when(seconds: u64) -> String {
    format!("{}, {:02}:{:02} UTC", relay::date(seconds), seconds / 3600 % 24, seconds / 60 % 60)
}

/// Moves the app's files of one wallet from `from` to `to`. Where `to` has one of them already nothing moves, and
/// a move that fails is undone.
fn carry(from: &Path, to: &Path) -> Result<(), String> {
    if OWN.iter().any(|name| to.join(name).exists()) {
        return Err(word("other.failed").to_owned());
    }
    let here: Vec<&str> = OWN.into_iter().filter(|name| from.join(name).exists()).collect();
    for (done, name) in here.iter().enumerate() {
        if fs::rename(from.join(name), to.join(name)).is_err() {
            for name in &here[..done] {
                let _ = fs::rename(to.join(name), from.join(name));
            }
            return Err(word("other.failed").to_owned());
        }
    }
    Ok(())
}

/// Sets the wallet in `folder` aside, the app's files of it with it: the name of its new folder, or none where
/// there was no wallet. If the app's files do not follow, the wallet is brought back.
fn set_aside(folder: &Path, service: &Service) -> Result<Option<String>, String> {
    // A passphrase kept for this wallet is forgotten first: if the wallet then stays, it is typed once more, and
    // it never lies beside the next wallet or is tried on it.
    #[cfg(feature = "public-test-network")]
    crate::remember::forget(folder).map_err(|e| e.to_string())?;
    let name = match service.ask("aside", &[]) {
        Ok(ok) => ok.get("name").text().map(str::to_owned).ok_or_else(|| word("other.failed").to_owned())?,
        Err(refusal) if refusal.code == "words" => return Ok(None),
        Err(_) => return Err(word("other.failed").to_owned()),
    };
    if let Err(failed) = carry(folder, &folder.join(&name)) {
        let _ = service.ask("back", &[("name", Value::Text(&name))]);
        return Err(failed);
    }
    Ok(Some(name))
}

/// Brings the wallet set aside as `name` back into `folder`, which holds none: the app's files of it first, so the
/// service finds its folder empty and removes it. If the wallet does not follow, they go back.
fn bring(folder: &Path, service: &Service, name: &str) -> Result<(), String> {
    let aside = folder.join(name);
    carry(&aside, folder)?;
    service.ask("back", &[("name", Value::Text(name))]).map(drop).map_err(|_| {
        let _ = carry(folder, &aside);
        word("other.failed").to_owned()
    })
}

/// Does `work` with the wallet's service, `kept` or one started for it, and ends that service: whether it was done,
/// and the wallets set aside after it.
fn with(
    folder: &Path,
    kept: Option<Arc<Service>>,
    work: impl FnOnce(&Service) -> Result<(), String>,
) -> (Result<(), String>, Vec<(String, u64)>) {
    let service = match kept.map_or_else(|| Service::start(folder, None).map(Arc::new), Ok) {
        Ok(service) => service,
        Err(failed) => return (Err(failed), Vec::new()),
    };
    let done = work(&service);
    let asides = asides(&service);
    service.stop();
    (done, asides)
}

/// Sets the wallet in `folder` aside for another, unless it holds a relay's bond, which only it can end.
pub fn another(folder: &Path, kept: Option<Arc<Service>>) -> (Result<(), String>, Vec<(String, u64)>) {
    with(folder, kept, |service| {
        // Asked of an open wallet; a locked one's bond on this computer is known by the node's file.
        if wallet::bonds(service).is_ok_and(|bonds| !bonds.is_empty()) {
            return Err(word("other.relay").to_owned());
        }
        set_aside(folder, service).map(drop)
    })
}

/// Brings the wallet set aside as `name` back into `folder`, the wallet there set aside first. If it does not come
/// back, the one that was there does.
pub fn returned(folder: &Path, name: &str) -> (Result<(), String>, Vec<(String, u64)>) {
    with(folder, None, |service| {
        let here = set_aside(folder, service)?;
        bring(folder, service, name).inspect_err(|_| {
            if let Some(here) = here {
                let _ = bring(folder, service, &here);
            }
        })
    })
}

/// The wallets set aside in `folder`, asked of a service started for the question alone.
pub fn asides_at(folder: &Path) -> Vec<(String, u64)> {
    with(folder, None, |_| Ok(())).1
}

impl App {
    /// Yes in the dialog: refused while this computer is a relay or the wallet holds a bond; else the node is
    /// stopped first, if one runs, and the wallet set aside.
    pub fn another_go(&mut self) -> Task<Message> {
        if crate::node::relays(&self.folder).is_some() || !self.relay.bonds.is_empty() {
            self.error = Some(word("other.relay").to_owned());
            return Task::none();
        }
        (self.another.1, self.error) = (true, None);
        if self.node.0.is_none() {
            return self.set_aside();
        }
        // The node mines to this wallet: it ends first, and starts again for the next one.
        self.halt(crate::After::Aside)
    }

    /// The wallet set aside, on a thread: its service goes with it.
    pub fn set_aside(&mut self) -> Task<Message> {
        let (folder, kept) = (self.folder.clone(), self.service.take());
        Task::perform(off(move || another(&folder, kept)), |(done, asides)| Message::Moved(done, asides))
    }

    /// A wallet set aside chosen on the first screen: brought back, on a thread.
    pub fn bring_back(&mut self, name: String) -> Task<Message> {
        self.busy = Some(Screen::Setup);
        let folder = self.folder.clone();
        Task::perform(off(move || returned(&folder, &name)), |(done, asides)| Message::Moved(done, asides))
    }

    /// A wallet was set aside or brought back, or neither: the app starts over on the folder as it now is, the
    /// first run where it holds no wallet and the lock where it holds one.
    pub fn moved(&mut self, done: Result<(), String>, asides: Vec<(String, u64)>) -> Task<Message> {
        let fresh = Self::at(self.folder.clone());
        let mut old = std::mem::replace(self, fresh);
        (self.tray, self.calls, self.watched) = (old.tray.take(), std::mem::take(&mut old.calls), old.watched);
        (self.asides, self.error) = (asides, done.err());
        // The first screen never asked what the wallet program can do: the lock does.
        let folder = self.folder.clone();
        let calls = if self.screen == Screen::Locked && self.calls.is_empty() {
            Task::perform(off(move || wallet::calls_at(&folder)), Message::Calls)
        } else {
            Task::none()
        };
        Task::batch([self.resume(), calls])
    }

    /// What a message about another wallet does; `None` for any other message.
    pub fn aside_step(&mut self, message: &Message) -> Option<Task<Message>> {
        Some(match message {
            // Asked from Settings, with the wallet open: from the lock, anyone at the computer for a minute could put
            // a wallet of their own in its place.
            Message::Another(open) if !self.another.1 && (!open || self.opened_now()) => {
                (self.another.0, self.error) = (*open, None);
                Task::none()
            }
            Message::AnotherGo if self.another == (true, false) => self.another_go(),
            Message::Return(name) if self.busy.is_none() => self.bring_back(name.clone()),
            Message::Moved(done, asides) => self.moved(done.clone(), asides.clone()),
            Message::Asides(asides) => {
                self.asides.clone_from(asides);
                Task::none()
            }
            _ => return None,
        })
    }

    /// The dialog that asks before the wallet is set aside.
    pub fn another(&self) -> Element<'_, Message> {
        let waits = self.another.1;
        let close = button(icon("x", 18.0, style::now().ink))
            .style(style::inside)
            .width(40)
            .height(40)
            .padding(10)
            .on_press(Message::Another(false));
        let no =
            button(text(word("other.cancel"))).style(style::tall).padding([14, 22]).on_press(Message::Another(false));
        let yes = button(text(word("other.title")).font(style::BOLD))
            .style(style::act)
            .padding([14, 24])
            .on_press_maybe((!waits).then_some(Message::AnotherGo));
        let title = text(word("other.title")).size(20).font(style::BOLD).color(style::now().head);
        let dialog = column![
            row![title.width(Length::Fill), close].align_y(iced::Alignment::Center),
            text(word("other.lead")).color(style::now().muted),
        ]
        .push(self.error.clone().map(|error| text(error).size(13).color(style::now().warn)))
        .push(row![space().width(Length::Fill), no, yes].spacing(12))
        .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }

    /// The wallets set aside, on the first screen: each opens again, the one set aside last first.
    pub fn set_aside_before(&self) -> Column<'_, Message> {
        let wallets = self.asides.iter().map(|(name, time)| {
            let said = column![
                text(word("other.back")).font(style::BOLD).color(style::now().head),
                text(when(*time)).size(14).color(style::now().muted),
            ];
            button(said.spacing(2))
                .style(style::choice(false))
                .padding([16, 20])
                .width(Length::Fill)
                .on_press_maybe(self.busy.is_none().then(|| Message::Return(name.clone())))
                .into()
        });
        Column::with_children(wallets).spacing(12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wallet_set_aside_shows_its_day_and_minute() {
        assert_eq!(when(1_797_688_920), "19 December 2026, 14:02 UTC");
    }

    #[test]
    fn the_apps_files_of_a_wallet_move_whole_and_never_onto_anothers() {
        let folder = std::env::temp_dir().join(format!("null0z-aside-{}", std::process::id()));
        let aside = folder.join("aside-1");
        fs::create_dir_all(&aside).expect("folders");
        for (name, kept) in [("address", "one"), ("relay", "203.0.113.7:18445"), ("look", "dark 2 2 3 2")] {
            fs::write(folder.join(name), kept).expect("written");
        }
        carry(&folder, &aside).expect("moved");
        assert!(aside.join("address").exists() && aside.join("relay").exists());
        // What is the computer's stays.
        assert!(folder.join("look").exists() && !folder.join("address").exists() && !aside.join("look").exists());
        // Another wallet's file is here now: the first one's do not come back over it.
        fs::write(folder.join("relay"), "198.51.100.4:18445").expect("written");
        carry(&aside, &folder).expect_err("refused");
        assert!(aside.join("address").exists() && !folder.join("address").exists());
        assert_eq!(fs::read_to_string(folder.join("relay")).expect("kept"), "198.51.100.4:18445");
        fs::remove_file(folder.join("relay")).expect("the test's own");
        carry(&aside, &folder).expect("moved back");
        assert_eq!(fs::read_to_string(folder.join("address")).expect("back"), "one");
        fs::remove_dir_all(folder).expect("removed");
    }

    /// A wallet set aside for another and brought back, live, in `NULL0Z_LIVE`, a folder with `peers` alone: the
    /// first wallet's files and the app's leave whole and come back whole, the second set aside in its turn.
    #[test]
    #[ignore = "makes two wallets in the folder; NULL0Z_LIVE, NULL0Z_PASS, the wallet beside the test"]
    fn aside_live() {
        let folder = std::path::PathBuf::from(std::env::var("NULL0Z_LIVE").expect("NULL0Z_LIVE"));
        let passphrase = wallet::Secret(std::env::var("NULL0Z_PASS").expect("NULL0Z_PASS"));
        let made = |address: &str| {
            let service = Service::start(&folder, None).expect("the service");
            service.ask("new", &[("passphrase", Value::Text(&passphrase.0))]).expect("made");
            service.stop();
            fs::write(folder.join("address"), address).expect("written");
            fs::read(folder.join("words")).expect("sealed words")
        };
        assert_eq!(asides_at(&folder), Vec::new());
        let first = made("first");
        let (done, listed) = another(&folder, None);
        done.expect("set aside");
        let [(name, _)] = &listed[..] else { panic!("one wallet aside: {listed:?}") };
        assert!(!folder.join("words").exists() && !folder.join("address").exists());
        assert_eq!(fs::read(folder.join(name).join("words")).expect("aside"), first);
        assert_eq!(fs::read_to_string(folder.join(name).join("address")).expect("aside"), "first");
        let second = made("second");
        let (done, listed) = returned(&folder, name);
        done.expect("brought back");
        assert_eq!(fs::read(folder.join("words")).expect("back"), first);
        assert_eq!(fs::read_to_string(folder.join("address")).expect("back"), "first");
        let [(other, _)] = &listed[..] else { panic!("the second aside, the first's folder gone: {listed:?}") };
        assert!(other != name && !folder.join(name).exists());
        assert_eq!(fs::read(folder.join(other).join("words")).expect("aside"), second);
        assert_eq!(fs::read_to_string(folder.join(other).join("address")).expect("aside"), "second");
        // The wallet brought back opens with its passphrase.
        let service = Service::start(&folder, None).expect("the service");
        service.ask("unlock", &[("passphrase", Value::Text(&passphrase.0))]).expect("unlocked");
        service.stop();
    }
}
