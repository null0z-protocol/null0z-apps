//! The look, taken from the site's stylesheet: neutral black, greys from loud to quiet, one green accent for the coin
//! and the one button that acts, red for errors only.

use iced::widget::{button, container, qr_code, text_input, toggler};
use iced::{Background, Border, Color, Font, Theme, border, theme};

/// The page's background.
pub const BG: Color = Color::from_rgb8(0x0c, 0x0c, 0x0c);
/// The side list's background.
pub const PANEL: Color = Color::from_rgb8(0x11, 0x12, 0x11);
/// Rules.
pub const LINE: Color = Color::from_rgb8(0x24, 0x26, 0x24);
/// Cards.
pub const CARD: Color = Color::from_rgb8(0x18, 0x1a, 0x18);
/// Cards' edges.
pub const EDGE: Color = Color::from_rgb8(0x27, 0x2a, 0x27);
/// A border that stands out a little more.
pub const EDGE2: Color = Color::from_rgb8(0x34, 0x37, 0x34);
/// Fields and the buttons inside cards.
pub const FIELD: Color = Color::from_rgb8(0x26, 0x29, 0x26);
/// The accent.
pub const GREEN: Color = Color::from_rgb8(0x3e, 0xe6, 0xb0);
/// The accent under the pointer.
pub const GREEN_HI: Color = Color::from_rgb8(0x84, 0xf2, 0xd0);
/// The accent's quiet form.
pub const QUIET: Color = Color::from_rgb8(0x1f, 0x9d, 0x78);
/// Headings.
pub const HEAD: Color = Color::WHITE;
/// Text.
pub const INK: Color = Color::from_rgb8(0xf1, 0xf3, 0xf1);
/// Text that says less.
pub const MUTED: Color = Color::from_rgb8(0xa3, 0xa1, 0x9b);
/// Labels and what is said quietly.
pub const DIM: Color = Color::from_rgb8(0x8a, 0x8f, 0x8b);
/// Hints in empty fields.
pub const FAINT: Color = Color::from_rgb8(0x7a, 0x7c, 0x78);
/// Errors and warnings.
pub const WARN: Color = Color::from_rgb8(0xff, 0x6a, 0x55);

/// Body text.
pub const SANS: Font = if cfg!(windows) { Font::with_name("Segoe UI") } else { Font::DEFAULT };
/// Titles: the body's face, heavier.
pub const BOLD: Font = Font { weight: iced::font::Weight::Semibold, ..SANS };
/// Labels, figures, addresses and the 24 words.
pub const MONO: Font = if cfg!(windows) { Font::with_name("Cascadia Mono") } else { Font::MONOSPACE };

/// The app's theme: its palette, for the widgets left to their defaults.
pub fn theme() -> Theme {
    Theme::custom(
        "Null0z",
        theme::Palette { background: BG, text: INK, primary: GREEN, success: GREEN, warning: WARN, danger: WARN },
    )
}

/// A card: a panel with a rounded edge.
pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD)),
        border: Border { color: EDGE, width: 1.0, radius: 18.0.into() },
        text_color: Some(INK),
        ..container::Style::default()
    }
}

/// The side list of screens.
pub fn side(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(PANEL)),
        border: Border { color: LINE, width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

/// The one button on a screen that acts: green, dark text.
pub fn act(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => GREEN_HI,
        button::Status::Disabled => FIELD,
        button::Status::Active => GREEN,
    };
    let text_color = if status == button::Status::Disabled { FAINT } else { Color::from_rgb8(0x03, 0x14, 0x0a) };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border::rounded(12),
        ..button::Style::default()
    }
}

/// Every other button: grey, round, its edge lit under the pointer.
pub fn plain(_: &Theme, status: button::Status) -> button::Style {
    let edge = if matches!(status, button::Status::Hovered | button::Status::Pressed) { QUIET } else { EDGE };
    let text_color = if status == button::Status::Disabled { FAINT } else { INK };
    button::Style {
        background: Some(CARD.into()),
        text_color,
        border: Border { color: edge, width: 1.0, radius: 99.0.into() },
        ..button::Style::default()
    }
}

/// A choice among several, as a card: its edge white when chosen.
pub fn choice(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let edge = if chosen {
            QUIET
        } else if status == button::Status::Hovered {
            EDGE2
        } else {
            EDGE
        };
        button::Style {
            background: Some(CARD.into()),
            text_color: INK,
            border: Border { color: edge, width: 1.0, radius: 16.0.into() },
            ..button::Style::default()
        }
    }
}

/// A screen in the side list: lit when it is the one shown.
pub fn nav(current: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: current.then_some(CARD.into()),
        text_color: if current || status == button::Status::Hovered { INK } else { MUTED },
        border: Border { color: if current { EDGE } else { Color::TRANSPARENT }, width: 1.0, radius: 10.0.into() },
        ..button::Style::default()
    }
}

/// One of Home's three ways on: a card that is a button.
pub fn tile(_: &Theme, status: button::Status) -> button::Style {
    let edge = if matches!(status, button::Status::Hovered | button::Status::Pressed) { QUIET } else { EDGE };
    button::Style {
        background: Some(CARD.into()),
        text_color: INK,
        border: Border { color: edge, width: 1.0, radius: 14.0.into() },
        ..button::Style::default()
    }
}

/// The ring beside one of two ways: in the accent when that way is chosen.
pub fn radio(chosen: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let color = if chosen { GREEN } else { EDGE2 };
        container::Style { border: Border { color, width: 1.5, radius: 99.0.into() }, ..container::Style::default() }
    }
}

/// The ring a payment's icon sits in.
pub fn ring(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(CARD)),
        border: Border { color: EDGE, width: 1.0, radius: 99.0.into() },
        ..container::Style::default()
    }
}

/// A shape of one colour, its corners round: the state's dot, a rule.
pub fn fill(colour: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(colour.into()),
        border: border::rounded(99),
        ..container::Style::default()
    }
}

/// One of a few ways side by side in a track: lit when it is the one chosen.
pub fn seg(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: chosen.then_some(FIELD.into()),
        text_color: if chosen || status == button::Status::Hovered { INK } else { DIM },
        border: border::rounded(99),
        ..button::Style::default()
    }
}

/// The track those ways sit in.
pub fn track(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        border: Border { color: EDGE, width: 1.0, radius: 99.0.into() },
        ..container::Style::default()
    }
}

/// A payment's state in a list: a word in a thin ring.
pub fn pill(_: &Theme) -> container::Style {
    container::Style { border: Border { color: EDGE, width: 1.0, radius: 99.0.into() }, ..container::Style::default() }
}

/// A field to type in.
pub fn field(_: &Theme, status: text_input::Status) -> text_input::Style {
    let edge = if matches!(status, text_input::Status::Focused { .. }) { QUIET } else { Color::TRANSPARENT };
    text_input::Style {
        background: Background::Color(FIELD),
        border: Border { color: edge, width: 1.0, radius: 12.0.into() },
        icon: DIM,
        placeholder: FAINT,
        value: INK,
        selection: QUIET,
    }
}

/// An amount typed straight onto its card, with no box of its own.
pub fn bare(_: &Theme, _: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: DIM,
        placeholder: FAINT,
        value: INK,
        selection: QUIET,
    }
}

/// The light ground a QR code lies on.
pub fn paper(_: &Theme) -> container::Style {
    container::Style { background: Some(INK.into()), border: border::rounded(14), ..container::Style::default() }
}

/// A QR code: dark cells on a light ground, the way every camera reads one.
pub fn code(_: &Theme) -> qr_code::Style {
    qr_code::Style { cell: BG, background: INK }
}

/// A button inside a card: field grey, no edge until the pointer is on it.
pub fn inside(_: &Theme, status: button::Status) -> button::Style {
    let edge =
        if matches!(status, button::Status::Hovered | button::Status::Pressed) { QUIET } else { Color::TRANSPARENT };
    let text_color = if status == button::Status::Disabled { FAINT } else { INK };
    button::Style {
        background: Some(FIELD.into()),
        text_color,
        border: Border { color: edge, width: 1.0, radius: 99.0.into() },
        ..button::Style::default()
    }
}

/// The quiet button beside the one that acts: as tall, its corners the same.
pub fn tall(_: &Theme, status: button::Status) -> button::Style {
    let edge = if matches!(status, button::Status::Hovered | button::Status::Pressed) { QUIET } else { EDGE };
    button::Style {
        background: Some(CARD.into()),
        text_color: INK,
        border: Border { color: edge, width: 1.0, radius: 12.0.into() },
        ..button::Style::default()
    }
}

/// A switch: the accent's quiet form with a white knob when on.
pub fn switch(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on =
        matches!(status, toggler::Status::Active { is_toggled: true } | toggler::Status::Hovered { is_toggled: true });
    toggler::Style {
        background: if on { QUIET } else { FIELD }.into(),
        background_border_width: 1.0,
        background_border_color: if on { QUIET } else { EDGE2 },
        foreground: if on { Color::WHITE } else { DIM }.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: None,
        padding_ratio: 0.1,
    }
}

/// One of the 24 words in its box: edged in the accent while typed in, in red when no wallet uses the word.
pub fn boxed(edge: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(CARD.into()),
        border: Border { color: edge, width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    }
}

/// A square of one colour with small round corners: an icon's ground, a thread's cell, a path's box.
pub fn block(colour: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(colour.into()),
        border: border::rounded(radius),
        ..container::Style::default()
    }
}

/// A dialog over the screen.
pub fn dialog(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x13, 0x15, 0x13).into()),
        border: Border { color: EDGE2, width: 1.0, radius: 22.0.into() },
        text_color: Some(INK),
        ..container::Style::default()
    }
}

/// The dark veil a dialog lies on.
pub fn veil(_: &Theme) -> container::Style {
    container::Style { background: Some(Color::from_rgba8(6, 6, 6, 0.78).into()), ..container::Style::default() }
}
