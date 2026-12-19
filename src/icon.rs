//! The icons every screen carries: 24 by 24, drawn as lines 1.8 wide with round ends, the coin's mark 2.1 wide. Each
//! takes the colour it is given.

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
    icon("mark", size, style::now().green)
}

/// The lines of the icon `name` alone, without the frame that sizes and colours them: for a drawing that holds it.
pub fn lines(name: &str) -> &'static str {
    let drawn = ICONS.iter().find(|(known, _)| *known == name).map_or("", |(_, drawn)| drawn);
    drawn.split_once('>').and_then(|(_, lines)| lines.strip_suffix("</svg>")).unwrap_or_default()
}

#[rustfmt::skip]
const ICONS: [(&str, &str); 30] = [
    ("mark", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='2.1' stroke-linecap='round' stroke-linejoin='round'><path d='M12 1.900 20.800 6.900v10.200L12 22.100 3.200 17.100V6.900z'/><rect x='9' y='6.900' width='6' height='10.200' rx='3'/><path d='M14.300 8 9.700 16'/></svg>"),
    ("home", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M4 11.500 12 4.500l8 7'/><path d='M6.500 10v9.500h11V10'/></svg>"),
    ("up", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 19V5'/><path d='M6 11l6-6 6 6'/></svg>"),
    ("down", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 5v14'/><path d='M6 13l6 6 6-6'/></svg>"),
    ("swap", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M7 4v16'/><path d='M3.500 7.500 7 4l3.500 3.500'/><path d='M17 20V4'/><path d='M13.500 16.500 17 20l3.500-3.500'/></svg>"),
    ("list", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M8.500 6.500H20'/><path d='M8.500 12H20'/><path d='M8.500 17.500H20'/><path d='M4 6.500h.500'/><path d='M4 12h.500'/><path d='M4 17.500h.500'/></svg>"),
    ("power", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3.500V12'/><path d='M7 6.500a7.500 7.500 0 1 0 10 0'/></svg>"),
    ("eye", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12z'/><circle cx='12' cy='12' r='2.600'/></svg>"),
    ("lock", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='5' y='10.500' width='14' height='9.500' rx='2.500'/><path d='M8.500 10.500V8a3.500 3.500 0 0 1 7 0v2.500'/></svg>"),
    ("shield", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3.500 19 6v5.500c0 4.300-2.900 7.600-7 9-4.100-1.400-7-4.700-7-9V6z'/></svg>"),
    ("globe", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='12' cy='12' r='8.500'/><path d='M3.500 12h17'/><path d='M12 3.500c3 3 3 14 0 17'/><path d='M12 3.500c-3 3-3 14 0 17'/></svg>"),
    ("right", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M9.500 6l6 6-6 6'/></svg>"),
    ("copy", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='8.500' y='8.500' width='11' height='11' rx='2.500'/><path d='M15.500 5.500v-.500a1.500 1.500 0 0 0-1.500-1.500H6A1.500 1.500 0 0 0 4.500 5v8A1.500 1.500 0 0 0 6 14.500h.500'/></svg>"),
    ("node", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='4' y='4.500' width='16' height='6' rx='2'/><rect x='4' y='13.500' width='16' height='6' rx='2'/><path d='M7.500 7.500h.500'/><path d='M7.500 16.500h.500'/></svg>"),
    ("pick", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3.500 19.500 7.750v8.500L12 20.500 4.500 16.250v-8.500z'/><path d='M4.500 7.750 12 12l7.500-4.250'/><path d='M12 12v8.500'/></svg>"),
    ("relay", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='5.500' cy='12' r='2.200'/><circle cx='18.500' cy='6' r='2.200'/><circle cx='18.500' cy='18' r='2.200'/><path d='M7.500 11 16.500 7'/><path d='M7.500 13l9 4'/></svg>"),
    ("help", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='12' cy='12' r='8.500'/><path d='M9.700 9.600a2.400 2.400 0 1 1 3.500 2.100c-.800.500-1.200 1-1.200 1.900'/><path d='M12 16.600h.010'/></svg>"),
    ("gear", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='12' cy='12' r='3'/><path d='M12 3.500v2.300M12 18.200v2.300M3.500 12h2.300M18.200 12h2.300M6 6l1.600 1.600M16.400 16.400 18 18M18 6l-1.600 1.600M7.600 16.400 6 18'/></svg>"),
    ("check", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M5 12.500l4.500 4.500L19 7.500'/></svg>"),
    ("plus", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 5.500v13'/><path d='M5.500 12h13'/></svg>"),
    ("minus", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M5.500 12h13'/></svg>"),
    ("stop", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='6.500' y='6.500' width='11' height='11' rx='2'/></svg>"),
    ("left", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M14.500 6l-6 6 6 6'/></svg>"),
    ("folder", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M3.500 7A1.500 1.500 0 0 1 5 5.500h4l2 2.500h8A1.500 1.500 0 0 1 20.500 9.500V17A1.500 1.500 0 0 1 19 18.500H5A1.500 1.500 0 0 1 3.500 17z'/></svg>"),
    ("x", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M6 6l12 12'/><path d='M18 6 6 18'/></svg>"),
    ("key", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='8' cy='12' r='3.500'/><path d='M11.500 12H21'/><path d='M17.500 12v3'/><path d='M20.500 12v2'/></svg>"),
    ("palette", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path d='M12 3a9 9 0 1 0 0 18c1.400 0 2-.900 2-1.800 0-1.300-1-1.700-1-2.700 0-.900.700-1.500 1.600-1.500H17a4 4 0 0 0 4-4c0-4.400-4-8-9-8z'/><path d='M7.500 12.500h.010'/><path d='M10.500 8.300h.010'/><path d='M15 8.800h.010'/></svg>"),
    ("card", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><rect x='3' y='5.500' width='18' height='13' rx='2'/><path d='M3 10h18'/><path d='M6.500 14.800h4'/></svg>"),
    ("more", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><path stroke-width='2.600' d='M12 5.500h.010M12 12h.010M12 18.500h.010'/></svg>"),
    ("clock", "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'><circle cx='12' cy='12' r='8.500'/><path d='M12 7.500V12l3 2'/></svg>"),
];
