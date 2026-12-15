//! Settings: the choices kept in the app's folder as the files `start` and the node read (`threads`, `fast`,
//! `rewards`) and the app's own (`idle`), and the screen that shows the folder and how long the wallet stays open.

use crate::{App, Message, cap, icon, note, style, word, words::said};
use iced::widget::{button, column, container, row, space, text, toggler};
use iced::{Alignment, Element, Length};
use std::fs;
use std::path::Path;

/// What the folder keeps of the person's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    /// How many threads mine.
    pub threads: u16,
    /// Whether mining uses fast mode.
    pub fast: bool,
    /// Whether mining pays the public balance.
    pub public: bool,
    /// The minutes the wallet stays open with nothing done in it: at most the 10 the wallet's service allows.
    pub idle: u64,
}

impl Kept {
    /// The choices `folder` keeps: one thread, light mode, the private balance and 10 minutes where it keeps none.
    pub fn read(folder: &Path) -> Self {
        let idle = fs::read_to_string(folder.join("idle")).unwrap_or_default();
        Self {
            threads: crate::node::threads(folder),
            fast: folder.join("fast").exists(),
            public: folder.join("rewards").exists(),
            // A file that says more than the service allows reads as 10.
            idle: idle.trim().parse().map_or(10, |idle: u64| idle.clamp(1, 10)),
        }
    }

    /// Writes the choices the node reads when it starts, and the app's own. Where mining pays is written with the
    /// address, once the wallet has given it.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let file = |name: &str| folder.join(name);
        let written = fs::write(file("threads"), self.threads.to_string())
            .and_then(|()| fs::write(file("idle"), self.idle.to_string()))
            .and_then(|()| match (self.fast, file("fast").exists()) {
                (true, false) => fs::write(file("fast"), ""),
                (false, true) => fs::remove_file(file("fast")),
                _ => Ok(()),
            });
        written.map_err(|e| e.to_string())
    }
}

/// The bytes of every file in `folder` and the folders in it.
pub fn size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Opens `folder` in the system's file manager.
pub fn open(folder: &Path) -> Result<(), String> {
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(program).arg(folder).spawn().map(drop).map_err(|e| e.to_string())
}

/// One of a few ways side by side in a track.
pub fn way<'a>(chosen: bool, name: String, pressed: Message) -> Element<'a, Message> {
    button(text(name)).style(style::seg(chosen)).padding([7, 18]).on_press(pressed).into()
}

/// One of a few ways that share the width of a card between them.
fn part<'a>(chosen: bool, name: String, pressed: Message) -> Element<'a, Message> {
    let name = text(name).width(Length::Fill).align_x(Alignment::Center).wrapping(text::Wrapping::None);
    button(name).style(style::seg(chosen)).padding([7, 4]).width(Length::Fill).on_press(pressed).into()
}

/// A rule across a card.
pub fn rule<'a>() -> Element<'a, Message> {
    container(space()).width(Length::Fill).height(1).style(style::block(style::LINE, 0.0)).into()
}

impl App {
    /// Settings: whether this computer runs a node and where the wallet reads the chain; the network, the folder
    /// and how long the wallet stays open.
    pub fn settings(&self) -> Element<'_, Message> {
        let (runs, stopping) = (self.runs(), self.stopping.is_some());
        let switch = toggler(runs && !stopping)
            .size(22)
            .style(style::switch)
            .on_toggle_maybe((!stopping).then_some(|on| if on { Message::Asking(true) } else { Message::Stop }));
        // This computer's only once the service reads from it: started beside it, or turned to it since.
        let own = self.service.as_ref().is_some_and(|service| service.reads_own(self.port()));
        let state = match (stopping, runs) {
            (true, _) => "settings.run.stopping",
            (_, true) => "settings.run.on",
            _ => "settings.run.off",
        };
        let reads = if runs && own {
            "settings.reads.own"
        } else if self.folder.join("store").with_extension("relays").exists() {
            "settings.reads.other"
        } else {
            "settings.reads.direct"
        };
        let computer = column![
            cap("settings.computer"),
            row![text(word("settings.run")).color(style::HEAD).width(Length::Fill), switch].align_y(Alignment::Center),
            note(word(state)),
            rule(),
            text(word("settings.reads")).color(style::HEAD),
            note(word(reads)),
        ]
        .spacing(14);
        let test = container(text(word("settings.network.test")).size(12)).style(style::pill).padding([2, 10]);
        let network = column![
            row![text(word("settings.network")).color(style::HEAD).width(Length::Fill), test]
                .align_y(Alignment::Center),
            note(word("settings.network.note")),
        ]
        .spacing(14);
        let megabytes = self.size.map(|size| format!(" \u{b7} {} MB", size.div_ceil(1_000_000)));
        let held = format!("{}{}", word("settings.data"), megabytes.unwrap_or_default()).to_uppercase();
        let open = button(
            row![icon("folder", 18.0, style::INK), text(word("settings.data.open"))]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .style(style::inside)
        .padding([9, 18])
        .on_press(Message::Folder);
        let path = container(
            text(self.folder.display().to_string()).font(style::MONO).size(13).wrapping(text::Wrapping::Glyph),
        )
        .style(style::block(style::FIELD, 12.0))
        .padding([12, 14])
        .width(Length::Fill);
        let data = column![
            row![text(held).font(style::MONO).size(11).color(style::DIM).width(Length::Fill), open]
                .align_y(Alignment::Center),
            path,
        ]
        .spacing(14);
        let minutes = |idle: u64| said("settings.min", &[("n", &idle.to_string())]);
        let idle = |idle: u64| part(self.kept.idle == idle, minutes(idle), Message::IdleFor(idle));
        let lock = container(row![idle(2), idle(5), idle(10)]).style(style::track).padding(3);
        let change = button(text(word("settings.pass.change")).size(14))
            .style(style::inside)
            .padding([9, 18])
            .on_press(Message::Changing(true));
        let changed = self.changing.1.then(|| text(word("settings.pass.changed")).size(13).color(style::GREEN));
        let passphrase = row![text(word("first.pass.one")).color(style::HEAD).width(Length::Fill)]
            .push(changed)
            .push(change)
            .spacing(12)
            .align_y(Alignment::Center);
        let wallet = column![cap("settings.wallet")]
            .push(self.can("change-passphrase").then_some(passphrase))
            .push(self.can("change-passphrase").then(rule))
            // On a line of its own: beside the three ways there is no room for it in a narrow window.
            .push(text(word("settings.lock")).color(style::HEAD))
            .push(lock)
            .spacing(14);
        let card = |inside| container(inside).style(style::card).padding(24).width(Length::Fill);
        row![
            column![card(computer)].width(Length::Fill),
            column![card(network), card(data), card(wallet)].spacing(24).width(Length::Fill),
        ]
        .spacing(24)
        .into()
    }

    /// The dialog that changes the passphrase: the one the wallet has, then the new one twice.
    pub fn changing(&self) -> Element<'_, Message> {
        let close = button(icon("x", 18.0, style::INK))
            .style(style::inside)
            .width(40)
            .height(40)
            .padding(10)
            .on_press(Message::Changing(false));
        let no =
            button(text(word("run.ask.no"))).style(style::tall).padding([14, 22]).on_press(Message::Changing(false));
        let yes = button(text(word("settings.pass.go")).font(style::BOLD))
            .style(style::act)
            .padding([14, 24])
            .on_press_maybe(self.busy.is_none().then_some(Message::Next));
        let title = text(word("settings.pass.title")).size(20).font(style::BOLD).color(style::HEAD);
        let dialog = column![
            row![title.width(Length::Fill), close].align_y(Alignment::Center),
            self.secret("settings.pass.now", 0, None),
            self.secret("settings.pass.new", 1, None),
            self.secret("first.pass.two", 2, None),
        ]
        .push(self.error.clone().map(|error| text(error).size(13).color(style::WARN)))
        .push(row![space().width(Length::Fill), no, yes].spacing(12))
        .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }
}
