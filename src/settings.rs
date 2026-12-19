//! Settings: the choices kept in the app's folder as the files `start` and the node read (`threads`, `fast`,
//! `rewards`) and the app's own (`idle`), and the screen that shows them, the app's look, the folder and how long
//! the wallet stays open.

use crate::{App, Message, cap, icon, note, style, word, words::said};
use iced::widget::{Row, button, column, container, row, space, text, toggler};
use iced::{Alignment, Color, Element, Length};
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
    container(space()).width(Length::Fill).height(1).style(style::block(style::now().line, 0.0)).into()
}

/// A row's icon, white on a small tile of `colour` that darkens a little toward its foot.
fn tile<'a>(drawn: &str, colour: Color) -> Element<'a, Message> {
    let foot = Color { r: colour.r * 0.8, g: colour.g * 0.8, b: colour.b * 0.8, a: 1.0 };
    container(icon(drawn, 18.0, Color::WHITE)).style(style::shaded(colour, foot, 9.0)).center_x(30).center_y(30).into()
}

/// A row of Settings: its icon on a tile of `colour`, its name, and at the right what sets it.
fn named<'a>(drawn: &str, colour: Color, name: &'static str, end: impl Into<Element<'a, Message>>) -> Row<'a, Message> {
    row![tile(drawn, colour), text(word(name)).color(style::now().head).width(Length::Fill), end.into()]
        .spacing(12)
        .align_y(Alignment::Center)
}

/// A card of Settings around `inside`.
fn card<'a>(inside: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(inside).style(style::card).padding(24).width(Length::Fill).into()
}

impl App {
    /// Settings: whether this computer runs a node and how the app looks; the network, the folder and how long the
    /// wallet stays open.
    pub fn settings(&self) -> Element<'_, Message> {
        let (runs, stopping) = (self.runs(), self.stopping.is_some());
        let switch = toggler(runs && !stopping)
            .size(22)
            .style(style::switch)
            .on_toggle_maybe((!stopping).then_some(|on| if on { Message::Asking(true) } else { Message::Stop }));
        let computer = column![
            cap("settings.computer"),
            named("node", Color::from_rgb8(0x7c, 0x5c, 0xff), "settings.run", switch)
        ]
        .push(stopping.then(|| note(word("settings.run.stopping"))))
        .spacing(14);
        // The switch is named for the theme in use.
        let theme = if self.look.dark { "settings.dark" } else { "settings.light" };
        let dark = toggler(self.look.dark).size(22).style(style::switch).on_toggle(Message::Dark);
        let edit = |which: usize| {
            button(icon("right", 18.0, style::now().ink))
                .style(style::inside)
                .padding(9)
                .on_press(Message::Card(Some(which)))
        };
        let appearance = column![
            cap("settings.look"),
            named("palette", Color::from_rgb8(0xe0, 0x12, 0x9a), theme, dark),
            rule(),
            named("card", Color::from_rgb8(0x23, 0xb9, 0x8a), "settings.card.private", edit(0)),
            rule(),
            named("card", Color::from_rgb8(0x3d, 0x7b, 0xff), "settings.card.public", edit(1)),
        ]
        .spacing(14);
        let test = container(text(word("settings.network.test")).size(12)).style(style::pill).padding([2, 10]);
        let network = named("globe", Color::from_rgb8(0x2f, 0x9b, 0xff), "settings.network", test);
        let megabytes = self.size.map(|size| format!(" \u{b7} {} MB", size.div_ceil(1_000_000)));
        let held = format!("{}{}", word("settings.data"), megabytes.unwrap_or_default()).to_uppercase();
        // The folder is drawn on the row's tile, so the button is its words alone and the size keeps to one line.
        let open =
            button(text(word("settings.data.open"))).style(style::inside).padding([9, 18]).on_press(Message::Folder);
        let path = container(
            text(self.folder.display().to_string()).font(style::MONO).size(13).wrapping(text::Wrapping::Glyph),
        )
        .style(style::block(style::now().field, 12.0))
        .padding([12, 14])
        .width(Length::Fill);
        let held = text(held).font(style::MONO).size(11).color(style::now().dim).width(Length::Fill);
        let data = column![
            row![tile("folder", Color::from_rgb8(0x6b, 0x72, 0x80)), held, open].spacing(12).align_y(Alignment::Center),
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
        let changed = self.changing.1.then(|| text(word("settings.pass.changed")).size(13).color(style::now().green));
        let change = row![].push(changed).push(change).spacing(12).align_y(Alignment::Center);
        let lock_now =
            button(icon("right", 18.0, style::now().ink)).style(style::inside).padding(9).on_press(Message::Lock);
        let another = button(icon("right", 18.0, style::now().ink))
            .style(style::inside)
            .padding(9)
            .on_press(Message::Another(true));
        let wallet = column![cap("settings.wallet")]
            .push(
                self.can("change-passphrase")
                    .then(|| named("key", Color::from_rgb8(0xff, 0x8a, 0x1f), "first.pass.one", change)),
            )
            .push(self.can("change-passphrase").then(rule))
            // On a line of its own: beside the three ways there is no room for it in a narrow window.
            .push(named("lock", Color::from_rgb8(0xe5, 0x48, 0x4d), "settings.lock.now", lock_now))
            .push(rule())
            .push(self.can("aside").then(|| named("swap", Color::from_rgb8(0x7c, 0x5c, 0xff), "other.title", another)))
            .push(self.can("aside").then(rule))
            .push(named("clock", Color::from_rgb8(0x6b, 0x72, 0x80), "settings.lock", space()))
            .push(lock)
            .spacing(14);
        // Shown while on, to turn it off; Locked's switch turns it on with a passphrase that opens the wallet.
        #[cfg(feature = "public-test-network")]
        let wallet = wallet.push(crate::remember::on(&self.folder).then(|| {
            let switch = toggler(true).size(22).style(style::switch).on_toggle(Message::Remember);
            named("shield", Color::from_rgb8(0xff, 0x8a, 0x1f), "locked.remember", switch)
        }));
        row![
            column![card(computer), card(appearance)].spacing(24).width(Length::Fill),
            column![card(network), card(data), card(wallet)].spacing(24).width(Length::Fill),
        ]
        .spacing(24)
        .into()
    }

    /// The dialog that changes the passphrase: the one the wallet has, then the new one twice.
    pub fn changing(&self) -> Element<'_, Message> {
        let close = button(icon("x", 18.0, style::now().ink))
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
        let title = text(word("settings.pass.title")).size(20).font(style::BOLD).color(style::now().head);
        let dialog = column![
            row![title.width(Length::Fill), close].align_y(Alignment::Center),
            self.secret("settings.pass.now", 0, None),
            self.secret("settings.pass.new", 1, None),
            self.secret("first.pass.two", 2, None),
        ]
        .push(self.error.clone().map(|error| text(error).size(13).color(style::now().warn)))
        .push(row![space().width(Length::Fill), no, yes].spacing(12))
        .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }
}
