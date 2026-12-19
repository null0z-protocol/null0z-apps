//! How the app looks, as the person chose: dark or light, and each balance card's colour and style. Kept in the app's
//! folder as the file `look`, which holds nothing of the wallet. The cards themselves, shaped like bank cards, and
//! the dialog that changes one.

use crate::{App, Message, cap, icon, style, word};
use iced::widget::svg::{Handle, Svg};
use iced::widget::{Row, button, column, container, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, padding};
use std::fs;
use std::path::Path;

/// The colours a card can have, each from its top to its bottom.
#[rustfmt::skip]
pub const FACES: [(Color, Color); 11] = [
    (Color::from_rgb8(0xff, 0x6a, 0x00), Color::from_rgb8(0xe5, 0x35, 0x0c)),
    (Color::from_rgb8(0xff, 0xc9, 0x28), Color::from_rgb8(0xf0, 0x9a, 0x00)),
    (Color::from_rgb8(0x23, 0xb9, 0x8a), Color::from_rgb8(0x0b, 0x75, 0x56)),
    (Color::from_rgb8(0x46, 0xa6, 0xff), Color::from_rgb8(0x1f, 0x5f, 0xe0)),
    (Color::from_rgb8(0x9d, 0x3b, 0xff), Color::from_rgb8(0x5a, 0x14, 0xc2)),
    (Color::from_rgb8(0xff, 0x66, 0xcc), Color::from_rgb8(0xe0, 0x12, 0x9a)),
    (Color::from_rgb8(0xff, 0x3b, 0x3b), Color::from_rgb8(0xb0, 0x00, 0x14)),
    (Color::from_rgb8(0xe2, 0xe6, 0xff), Color::from_rgb8(0x94, 0xa2, 0xea)),
    (Color::from_rgb8(0xe8, 0xc6, 0x72), Color::from_rgb8(0x8f, 0x6f, 0x1f)),
    (Color::from_rgb8(0x3c, 0x3f, 0x43), Color::from_rgb8(0x0c, 0x0d, 0x0e)),
    (Color::from_rgb8(0x2c, 0x3e, 0x57), Color::from_rgb8(0x14, 0x1c, 0x28)),
];

/// A card's styles: its colour alone, the coin's mark small in a corner, or large behind a sweep of light.
pub const STYLES: usize = 3;

/// What the folder keeps of how the app looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Whether the app is drawn dark; light if not.
    pub dark: bool,
    /// The private card and the public one: which of `FACES` each wears, and its style.
    pub cards: [(usize, usize); 2],
}

impl Default for Look {
    /// Dark, a green private card and a blue public one, each with the large mark.
    fn default() -> Self {
        Self { dark: true, cards: [(2, 2), (3, 2)] }
    }
}

impl Look {
    /// The look `folder` keeps: the default for whatever its file lacks or says wrongly.
    pub fn read(folder: &Path) -> Self {
        let kept = fs::read_to_string(folder.join("look")).unwrap_or_default();
        let mut parts = kept.split_whitespace();
        let dark = parts.next() != Some("light");
        let mut below = |most: usize, or: usize| {
            parts.next().and_then(|part| part.parse().ok()).filter(|kept| *kept < most).unwrap_or(or)
        };
        let cards = Self::default().cards.map(|(colour, style)| (below(FACES.len(), colour), below(STYLES, style)));
        Self { dark, cards }
    }

    /// Writes the look to `folder`: `dark` or `light`, then each card's colour and style.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let theme = if self.dark { "dark" } else { "light" };
        let [(private, private_style), (public, public_style)] = self.cards;
        let kept = format!("{theme} {private} {private_style} {public} {public_style}\n");
        fs::write(folder.join("look"), kept).map_err(|e| e.to_string())
    }
}

/// What is written on a card whose top is `top`: dark on a pale colour, else white.
fn ink(top: Color) -> Color {
    let [red, green, blue, _] = top.into_rgba8().map(u32::from);
    if (red * 299 + green * 587 + blue * 114) / 1000 > 165 { Color::from_rgb8(0x14, 0x16, 0x1a) } else { Color::WHITE }
}

/// A card's face, five high for eight wide and as wide as it is given: the colour `colour` of `FACES` from top to
/// bottom, the corners round, and what `style` adds, all in white: for 1 the coin's mark small in the corner, for 2
/// a sweep of light across the lower half and a ring at the right with the mark in it.
fn face<'a>(colour: usize, style: usize) -> Svg<'a, iced::Theme> {
    let hex = |colour: Color| {
        let [red, green, blue, _] = colour.into_rgba8();
        format!("#{red:02x}{green:02x}{blue:02x}")
    };
    let (top, bottom) = FACES[colour];
    let mark = |x: u32, y: u32, side: f32, opacity: f32| {
        format!(
            "<g transform='translate({x} {y}) scale({})' opacity='{opacity}' fill='none' stroke='#fff' \
             stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'>{}</g>",
            side / 24.0,
            icon::lines("mark"),
        )
    };
    let over = match style {
        1 => mark(1350, 750, 160.0, 0.69),
        2 => format!(
            "<ellipse cx='1000' cy='1430' rx='1560' ry='970' fill='#fff' fill-opacity='0.08'/>\
             <circle cx='1280' cy='520' r='500' fill='none' stroke='#fff' stroke-opacity='0.18' stroke-width='85'/>{}",
            mark(980, 220, 600.0, 0.33),
        ),
        _ => String::new(),
    };
    // Drawn larger than any window shows it, so the widget always scales it down to its width and keeps its shape.
    let drawn = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1600 1000'><defs>\
         <linearGradient id='g' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='{}'/>\
         <stop offset='1' stop-color='{}'/></linearGradient>\
         <clipPath id='c'><rect width='1600' height='1000' rx='88'/></clipPath></defs>\
         <g clip-path='url(#c)'><rect width='1600' height='1000' fill='url(#g)'/>{over}</g>\
         <rect x='2' y='2' width='1596' height='996' rx='86' fill='none' stroke='#fff' stroke-opacity='0.19' \
         stroke-width='4'/></svg>",
        hex(top),
        hex(bottom),
    );
    Svg::new(Handle::from_memory(drawn.into_bytes())).width(Length::Fill)
}

impl App {
    /// A balance's card, the private one (0) or the public one: its name at the top, the amount large under it, the
    /// network at the foot, on the face the person chose; with `more`, the dots that open its dialog.
    pub fn card(&self, which: usize, more: bool) -> Element<'_, Message> {
        let (colour, style) = self.look.cards[which];
        let ink = ink(FACES[colour].0);
        let faint = |alpha: f32| Color { a: alpha, ..ink };
        let (name, drawn) = if which == 0 { ("home.private", "shield") } else { ("home.public", "globe") };
        // Nothing is known of a wallet that may have been paid before: only one made here opens with its balances.
        let amount = self.balances.as_ref().map_or("\u{2026}", |(private, public)| [private, public][which]);
        let amount = self.amount(amount.to_owned());
        // A long amount is drawn smaller, to stay inside its card in the smallest window.
        let size = match amount.chars().count() {
            0..=9 => 34,
            10..=12 => 27,
            _ => 20,
        };
        let dots = more.then(|| {
            button(icon("more", 20.0, faint(0.85))).style(button::text).padding(8).on_press(Message::Card(Some(which)))
        });
        let top = row![
            icon(drawn, 18.0, faint(0.85)),
            text(word(name)).font(style::BOLD).color(faint(0.9)).width(Length::Fill)
        ]
        .push(dots)
        .spacing(8)
        .height(36)
        .align_y(Alignment::Center);
        // An amount from before the chain is read says so beside itself: a payment may have come since.
        let so_far = (self.balances.is_some() && !self.read()).then(|| text(word("home.so_far")).size(13).color(ink));
        let sum = row![
            text(amount).size(size).font(style::BOLD).color(ink),
            text(word("unit.nlz")).size(size).color(faint(0.6)),
        ]
        .push(so_far)
        .spacing(8)
        .align_y(Alignment::End);
        let network = text(word("state.network.test").to_uppercase()).font(style::MONO).size(10).color(faint(0.6));
        let written = column![top, sum, space().height(Length::Fill), network]
            .padding(padding::top(14).left(22).right(10).bottom(16));
        stack![face(colour, style), written].width(Length::Fill).into()
    }

    /// The dialog that changes a card: the card as it is, its three styles and its colours, the one chosen ringed.
    pub fn card_editing(&self, which: usize) -> Element<'_, Message> {
        let (colour, style) = self.look.cards[which];
        let close = button(icon("x", 18.0, style::now().ink))
            .style(style::inside)
            .width(40)
            .height(40)
            .padding(10)
            .on_press(Message::Card(None));
        let title = if which == 0 { "settings.card.private" } else { "settings.card.public" };
        let title = text(word(title)).size(20).font(style::BOLD).color(style::now().head);
        let styles = (0..STYLES).map(|at| {
            button(face(colour, at))
                .style(style::ringed(at == style, 12.0))
                .padding(4)
                .width(Length::Fill)
                .on_press(Message::Styled(at))
                .into()
        });
        let colours = FACES.iter().enumerate().map(|(at, (top, bottom))| {
            button(container(space()).width(32).height(32).style(style::shaded(*top, *bottom, 99.0)))
                .style(style::ringed(at == colour, 99.0))
                .padding(4)
                .on_press(Message::Colour(at))
                .into()
        });
        let dialog = column![
            row![title.width(Length::Fill), close].align_y(Alignment::Center),
            container(container(self.card(which, false)).max_width(360)).center_x(Length::Fill),
            column![cap("card.style"), Row::with_children(styles).spacing(8)].spacing(10),
            column![cap("card.colour"), Row::with_children(colours).spacing(4)].spacing(10),
        ]
        .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }

    /// What a choice of the app's look does, and whether `message` was one: dark or light, a card's dialog opened or
    /// closed, its colour or its style.
    pub fn looks(&mut self, message: &Message) -> bool {
        match (message, self.editing) {
            (&Message::Dark(dark), _) => self.look.dark = dark,
            (&Message::Card(which), _) => self.editing = which,
            (&Message::Colour(colour), Some(which)) => self.look.cards[which].0 = colour,
            (&Message::Styled(style), Some(which)) => self.look.cards[which].1 = style,
            _ => return false,
        }
        style::set(!self.look.dark);
        if !matches!(message, Message::Card(_)) {
            self.error = self.look.write(&self.folder).err();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_reads_back_and_a_file_that_says_wrong_reads_as_the_default() {
        let folder = std::env::temp_dir().join(format!("null0z-look-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        assert_eq!(Look::read(&folder), Look::default());
        let look = Look { dark: false, cards: [(10, 0), (7, 1)] };
        look.write(&folder).expect("written");
        assert_eq!(Look::read(&folder), look);
        // A colour or a style past the last is not taken, and what follows it still is.
        fs::write(folder.join("look"), "dark 11 1 x 3").expect("written by hand");
        assert_eq!(Look::read(&folder), Look { dark: true, cards: [(2, 1), (3, 2)] });
        fs::remove_dir_all(folder).expect("removed");
    }

    #[test]
    fn a_pale_card_is_written_on_in_dark() {
        let pale: Vec<usize> = (0..FACES.len()).filter(|at| ink(FACES[*at].0) != Color::WHITE).collect();
        assert_eq!(pale, [1, 7, 8]);
    }
}
