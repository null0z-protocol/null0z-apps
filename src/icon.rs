//! The designs' icons (null0z-design, the symbols every screen carries): 24 by 24, drawn as lines 1.8 wide with
//! round ends, the coin's mark 2.1 wide. Each takes the colour it is given.

use crate::style;
use iced::widget::svg::{self, Handle, Svg};
use iced::{Color, Theme};

/// The icon `name` drawn `size` wide in `colour`, or nothing drawn for a name the table lacks.
pub fn icon<'a>(name: &str, size: f32, colour: Color) -> Svg<'a, Theme> {
    let drawn = ICONS.iter().find(|(known, _)| *known == name).map_or("", |(_, drawn)| drawn);
    Svg::new(Handle::from_memory(drawn.as_bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(colour) })
}

/// The coin's mark, green.
pub fn mark<'a>(size: f32) -> Svg<'a, Theme> {
    icon("mark", size, style::GREEN)
}

#[rustfmt::skip]
const ICONS: [(&str, &str); 14] = [
    ("mark", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'><path d='M12 1.900 20.800 6.900v10.200L12 22.100 3.200 17.100V6.900z'/><rect x='9' y='6.900' width='6' height='10.200' rx='3'/><path d='M14.300 8 9.700 16'/></svg>"),
    ("home", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M4 11.500 12 4.500l8 7'/><path d='M6.500 10v9.500h11V10'/></svg>"),
    ("up", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 19V5'/><path d='M6 11l6-6 6 6'/></svg>"),
    ("down", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 5v14'/><path d='M6 13l6 6 6-6'/></svg>"),
    ("swap", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M7 4v16'/><path d='M3.500 7.500 7 4l3.500 3.500'/><path d='M17 20V4'/><path d='M13.500 16.500 17 20l3.500-3.500'/></svg>"),
    ("list", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M8.500 6.500H20'/><path d='M8.500 12H20'/><path d='M8.500 17.500H20'/><path d='M4 6.500h.500'/><path d='M4 12h.500'/><path d='M4 17.500h.500'/></svg>"),
    ("route", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='5' cy='18' r='2'/><circle cx='12' cy='6' r='2'/><circle cx='19' cy='18' r='2'/><path d='M6 16.300l5-8.600'/><path d='M13 7.700l5 8.600'/></svg>"),
    ("power", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3.500V12'/><path d='M7 6.500a7.500 7.500 0 1 0 10 0'/></svg>"),
    ("eye", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12z'/><circle cx='12' cy='12' r='2.600'/></svg>"),
    ("lock", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='5' y='10.500' width='14' height='9.500' rx='2.500'/><path d='M8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500'/></svg>"),
    ("shield", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3.500 19 6v5.500c0 4.300-2.900 7.600-7 9-4.100-1.400-7-4.700-7-9V6z'/></svg>"),
    ("globe", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='12' cy='12' r='8.500'/><path d='M3.500 12h17'/><path d='M12 3.500c3 3 3 14 0 17'/><path d='M12 3.500c-3 3-3 14 0 17'/></svg>"),
    ("right", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M9.500 6l6 6-6 6'/></svg>"),
    ("copy", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='8.500' y='8.500' width='11' height='11' rx='2.500'/><path d='M15.500 5.500v-.500a1.500 1.500 0 0 0-1.500-1.500H6A1.500 1.500 0 0 0 4.500 5v8A1.500 1.500 0 0 0 6 14.500h.500'/></svg>"),
];
