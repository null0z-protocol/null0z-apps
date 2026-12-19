//! The look, taken from the site's stylesheet: neutral black with a green accent, or the explorer's white with a blue
//! one; greys from loud to quiet, the accent for the coin and the one button that acts, red for errors only.

use iced::widget::{button, container, qr_code, text_input, toggler};
use iced::{Background, Border, Color, Font, Radians, Theme, border, gradient, theme};
use std::sync::atomic::{AtomicBool, Ordering};

/// The colours of one theme.
pub struct Palette {
    /// The page's background.
    pub bg: Color,
    /// The side list's background.
    pub panel: Color,
    /// Rules.
    pub line: Color,
    /// Cards.
    pub card: Color,
    /// Cards' edges.
    pub edge: Color,
    /// A border that stands out a little more.
    pub edge2: Color,
    /// Fields and the buttons inside cards.
    pub field: Color,
    /// The accent: green on dark, blue on light.
    pub green: Color,
    /// The accent under the pointer.
    pub green_hi: Color,
    /// The accent's quiet form.
    pub quiet: Color,
    /// Headings.
    pub head: Color,
    /// Text.
    pub ink: Color,
    /// Text that says less.
    pub muted: Color,
    /// Labels and what is said quietly.
    pub dim: Color,
    /// Hints in empty fields.
    pub faint: Color,
    /// Errors and warnings.
    pub warn: Color,
    /// Text on the accent.
    pub on_green: Color,
    /// A dialog's ground.
    pub dialog: Color,
    /// The veil a dialog lies on.
    pub veil: Color,
}

#[rustfmt::skip]
const DARK: Palette = Palette {
    bg:       Color::from_rgb8(0x0c, 0x0c, 0x0c),
    panel:    Color::from_rgb8(0x11, 0x12, 0x11),
    line:     Color::from_rgb8(0x24, 0x26, 0x24),
    card:     Color::from_rgb8(0x18, 0x1a, 0x18),
    edge:     Color::from_rgb8(0x27, 0x2a, 0x27),
    edge2:    Color::from_rgb8(0x34, 0x37, 0x34),
    field:    Color::from_rgb8(0x26, 0x29, 0x26),
    green:    Color::from_rgb8(0x3e, 0xe6, 0xb0),
    green_hi: Color::from_rgb8(0x84, 0xf2, 0xd0),
    quiet:    Color::from_rgb8(0x1f, 0x9d, 0x78),
    head:     Color::WHITE,
    ink:      Color::from_rgb8(0xf1, 0xf3, 0xf1),
    muted:    Color::from_rgb8(0xa3, 0xa1, 0x9b),
    dim:      Color::from_rgb8(0x8a, 0x8f, 0x8b),
    faint:    Color::from_rgb8(0x7a, 0x7c, 0x78),
    warn:     Color::from_rgb8(0xff, 0x6a, 0x55),
    on_green: Color::from_rgb8(0x03, 0x14, 0x0a),
    dialog:   Color::from_rgb8(0x13, 0x15, 0x13),
    veil:     Color::from_rgba8(6, 6, 6, 0.78),
};

// The explorer's blue and white: there the accent is blue.
#[rustfmt::skip]
const LIGHT: Palette = Palette {
    bg:       Color::from_rgb8(0xf8, 0xf9, 0xfa),
    panel:    Color::WHITE,
    line:     Color::from_rgb8(0xe9, 0xec, 0xef),
    card:     Color::WHITE,
    edge:     Color::from_rgb8(0xe9, 0xec, 0xef),
    edge2:    Color::from_rgb8(0xde, 0xe2, 0xe6),
    field:    Color::from_rgb8(0xee, 0xf1, 0xf4),
    green:    Color::from_rgb8(0x07, 0x84, 0xc3),
    green_hi: Color::from_rgb8(0x06, 0x6f, 0xa5),
    quiet:    Color::from_rgb8(0x07, 0x84, 0xc3),
    head:     Color::from_rgb8(0x21, 0x25, 0x29),
    ink:      Color::from_rgb8(0x21, 0x25, 0x29),
    muted:    Color::from_rgb8(0x6c, 0x75, 0x7d),
    dim:      Color::from_rgb8(0x8c, 0x98, 0xa4),
    faint:    Color::from_rgb8(0x8c, 0x98, 0xa4),
    warn:     Color::from_rgb8(0xcf, 0x3a, 0x24),
    on_green: Color::WHITE,
    dialog:   Color::WHITE,
    veil:     Color::from_rgba8(33, 37, 41, 0.45),
};

/// Whether the light palette is the one drawn with. One for the process: every screen is drawn in one theme.
static LIGHT_ON: AtomicBool = AtomicBool::new(false);

/// Draws in the light palette (`true`) or the dark one from now on.
pub fn set(light: bool) {
    LIGHT_ON.store(light, Ordering::Relaxed);
}

/// The colours drawn with now.
pub fn now() -> &'static Palette {
    if LIGHT_ON.load(Ordering::Relaxed) { &LIGHT } else { &DARK }
}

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
        theme::Palette {
            background: now().bg,
            text: now().ink,
            primary: now().green,
            success: now().green,
            warning: now().warn,
            danger: now().warn,
        },
    )
}

/// A card: a panel with a rounded edge.
pub fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(now().card)),
        border: Border { color: now().edge, width: 1.0, radius: 18.0.into() },
        text_color: Some(now().ink),
        ..container::Style::default()
    }
}

/// The side list of screens.
pub fn side(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(now().panel)),
        border: Border { color: now().line, width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

/// The one button on a screen that acts: in the accent, its text dark on the dark theme's green and white on the light
/// theme's blue.
pub fn act(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => now().green_hi,
        button::Status::Disabled => now().field,
        button::Status::Active => now().green,
    };
    let text_color = if status == button::Status::Disabled { now().faint } else { now().on_green };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border::rounded(12),
        ..button::Style::default()
    }
}

/// Every other button: grey, round, its edge lit under the pointer.
pub fn plain(_: &Theme, status: button::Status) -> button::Style {
    let edge =
        if matches!(status, button::Status::Hovered | button::Status::Pressed) { now().quiet } else { now().edge };
    let text_color = if status == button::Status::Disabled { now().faint } else { now().ink };
    button::Style {
        background: Some(now().card.into()),
        text_color,
        border: Border { color: edge, width: 1.0, radius: 99.0.into() },
        ..button::Style::default()
    }
}

/// A choice among several, as a card: its edge white when chosen.
pub fn choice(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let edge = if chosen {
            now().quiet
        } else if status == button::Status::Hovered {
            now().edge2
        } else {
            now().edge
        };
        button::Style {
            background: Some(now().card.into()),
            text_color: now().ink,
            border: Border { color: edge, width: 1.0, radius: 16.0.into() },
            ..button::Style::default()
        }
    }
}

/// A screen in the side list: lit when it is the one shown.
pub fn nav(current: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: current.then_some(now().card.into()),
        text_color: if current || status == button::Status::Hovered { now().ink } else { now().muted },
        border: Border {
            color: if current { now().edge } else { Color::TRANSPARENT },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..button::Style::default()
    }
}

/// One of Home's three ways on: a card that is a button.
pub fn tile(_: &Theme, status: button::Status) -> button::Style {
    let edge =
        if matches!(status, button::Status::Hovered | button::Status::Pressed) { now().quiet } else { now().edge };
    button::Style {
        background: Some(now().card.into()),
        text_color: now().ink,
        border: Border { color: edge, width: 1.0, radius: 14.0.into() },
        ..button::Style::default()
    }
}

/// The ring beside one of two ways: in the accent when that way is chosen.
pub fn radio(chosen: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let color = if chosen { now().green } else { now().edge2 };
        container::Style { border: Border { color, width: 1.5, radius: 99.0.into() }, ..container::Style::default() }
    }
}

/// The ring a payment's icon sits in.
pub fn ring(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(now().card)),
        border: Border { color: now().edge, width: 1.0, radius: 99.0.into() },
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
        background: chosen.then_some(now().field.into()),
        text_color: if chosen || status == button::Status::Hovered { now().ink } else { now().dim },
        border: border::rounded(99),
        ..button::Style::default()
    }
}

/// The track those ways sit in.
pub fn track(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(now().bg)),
        border: Border { color: now().edge, width: 1.0, radius: 99.0.into() },
        ..container::Style::default()
    }
}

/// A payment's state in a list: a word in a thin ring.
pub fn pill(_: &Theme) -> container::Style {
    container::Style {
        border: Border { color: now().edge, width: 1.0, radius: 99.0.into() },
        ..container::Style::default()
    }
}

/// A field to type in.
pub fn field(_: &Theme, status: text_input::Status) -> text_input::Style {
    let edge = if matches!(status, text_input::Status::Focused { .. }) { now().quiet } else { Color::TRANSPARENT };
    text_input::Style {
        background: Background::Color(now().field),
        border: Border { color: edge, width: 1.0, radius: 12.0.into() },
        icon: now().dim,
        placeholder: now().faint,
        value: now().ink,
        selection: now().quiet,
    }
}

/// An amount typed straight onto its card, with no box of its own.
pub fn bare(_: &Theme, _: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: now().dim,
        placeholder: now().faint,
        value: now().ink,
        selection: now().quiet,
    }
}

/// The light ground a QR code lies on, in either theme.
pub fn paper(_: &Theme) -> container::Style {
    container::Style { background: Some(DARK.ink.into()), border: border::rounded(14), ..container::Style::default() }
}

/// A QR code: dark cells on a light ground in either theme, the way every camera reads one.
pub fn code(_: &Theme) -> qr_code::Style {
    qr_code::Style { cell: DARK.bg, background: DARK.ink }
}

/// A button inside a card: field grey, no edge until the pointer is on it.
pub fn inside(_: &Theme, status: button::Status) -> button::Style {
    let edge = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        now().quiet
    } else {
        Color::TRANSPARENT
    };
    let text_color = if status == button::Status::Disabled { now().faint } else { now().ink };
    button::Style {
        background: Some(now().field.into()),
        text_color,
        border: Border { color: edge, width: 1.0, radius: 99.0.into() },
        ..button::Style::default()
    }
}

/// The quiet button beside the one that acts: as tall, its corners the same.
pub fn tall(_: &Theme, status: button::Status) -> button::Style {
    let edge =
        if matches!(status, button::Status::Hovered | button::Status::Pressed) { now().quiet } else { now().edge };
    button::Style {
        background: Some(now().card.into()),
        text_color: now().ink,
        border: Border { color: edge, width: 1.0, radius: 12.0.into() },
        ..button::Style::default()
    }
}

/// A switch: the accent's quiet form with a white knob when on.
pub fn switch(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on =
        matches!(status, toggler::Status::Active { is_toggled: true } | toggler::Status::Hovered { is_toggled: true });
    toggler::Style {
        background: if on { now().quiet } else { now().field }.into(),
        background_border_width: 1.0,
        background_border_color: if on { now().quiet } else { now().edge2 },
        foreground: if on { Color::WHITE } else { now().dim }.into(),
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
        background: Some(now().card.into()),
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
        background: Some(now().dialog.into()),
        border: Border { color: now().edge2, width: 1.0, radius: 22.0.into() },
        text_color: Some(now().ink),
        ..container::Style::default()
    }
}

/// The veil a dialog lies on.
pub fn veil(_: &Theme) -> container::Style {
    container::Style { background: Some(now().veil.into()), ..container::Style::default() }
}

/// A shape that runs from `top` down to `bottom`, its corners rounded by `radius`: the tile under a row's icon, a
/// card's colour to choose.
pub fn shaded(top: Color, bottom: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(gradient::Linear::new(Radians::PI).add_stop(0.0, top).add_stop(1.0, bottom).into()),
        border: border::rounded(radius),
        ..container::Style::default()
    }
}

/// A choice shown by its look alone: ringed when it is the one chosen.
pub fn ringed(chosen: bool, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, _| button::Style {
        border: Border {
            color: if chosen { now().head } else { Color::TRANSPARENT },
            width: 2.0,
            radius: radius.into(),
        },
        ..button::Style::default()
    }
}
