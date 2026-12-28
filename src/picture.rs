//! The picture of an NFT and what its card says, for one the person opens. The files are a stranger's: they come over
//! `files`, and `null0z-picture`, a program apart (`picture` in this folder), checks, opens and draws them and answers with
//! pixels and words. So nothing here reads a card or a picture of anyone's, and that program has nothing of the wallet's:
//! it is started for one NFT, with its public data and no more, and ended after it. On Windows it runs from the folder for
//! programs that are trusted less, and can then change no file outside it and look into no other program.

use crate::files::Maker;
use crate::{Message, beneath, style, wallet};
use iced::widget::svg::{Handle, Svg};
use iced::widget::{column, container, text};
use iced::{Element, Length};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

/// Most pixels a picture is wide or high here: it is shown at half that, more on a dense screen.
const SIDE: u32 = 640;
/// Most files asked for: a card, 8 tables, 16 pictures, and the image where a drawing cannot be had.
const FILES: usize = 26;
/// Most bytes of a file.
const FILE: usize = 1 << 20;
/// Most bytes of what the card says that is shown, each of the three.
const WORDS: usize = 4_096;
/// How long the program apart has for one NFT, its files fetched. It gives up on a picture after two seconds by itself.
const WAIT: Duration = Duration::from_secs(60);
/// How many of the NFTs looked at keep their picture until the wallet locks.
const KEPT: usize = 24;

/// What is shown of an NFT: its picture, if there is one, and the card's name, collection and description. They are
/// anyone's to choose, so they stand in a frame of their own, apart from the wallet's lines.
#[derive(Clone, Debug)]
pub struct Look {
    picture: Option<Handle>,
    says: [String; 3],
}

/// How far the picture of one is.
#[derive(Clone, Debug)]
pub enum Looked {
    /// Its files are on their way.
    Asked,
    /// There is none, or its address did not answer.
    Nothing,
    /// Here it is.
    Had(Look),
}

/// The NFTs looked at since the wallet was opened, by their data.
#[derive(Debug, Default)]
pub struct Pictures(Vec<(String, Looked)>);

impl Pictures {
    /// How far the picture of the one with this data is, if it was ever asked for.
    pub fn of(&self, data: &str) -> Option<&Looked> {
        self.0.iter().find(|(of, _)| of == data).map(|(_, looked)| looked)
    }

    /// Notes that the picture is asked for: `false` if it is here or on its way.
    pub fn asks(&mut self, data: &str) -> bool {
        if matches!(self.of(data), Some(Looked::Asked | Looked::Had(_))) {
            return false;
        }
        self.0.retain(|(of, _)| of != data);
        if self.0.len() == KEPT {
            self.0.remove(0);
        }
        self.0.push((data.to_owned(), Looked::Asked));
        true
    }

    /// Takes what came of it, unless the wallet was locked meanwhile and forgot that it asked.
    pub fn had(&mut self, data: &str, look: Option<Look>) {
        if let Some((_, looked)) = self.0.iter_mut().find(|(of, _)| of == data) {
            *looked = look.map_or(Looked::Nothing, Looked::Had);
        }
    }

    /// The picture for a line of the list, if it is here.
    pub fn small<'a>(&self, data: &str) -> Option<Element<'a, Message>> {
        let Looked::Had(look) = self.of(data)? else { return None };
        Some(Svg::new(look.picture.clone()?).width(40).height(40).into())
    }
}

impl Look {
    /// The picture in its frame, and under it what the card says.
    pub fn framed<'a>(&self) -> Element<'a, Message> {
        let [name, collection, description] = &self.says;
        let picture = self.picture.clone().map(|picture| Svg::new(picture).width(Length::Fill).height(260));
        let said = |said: &String| (!said.is_empty()).then(|| beneath(said.clone()));
        // The name keeps to one line, and what of it does not fit is cut.
        let name = text(name.clone()).font(style::BOLD).wrapping(text::Wrapping::None);
        let words = column![container(name).clip(true)].push(said(collection)).push(said(description)).spacing(6);
        let framed = column![].push(picture).push(words).spacing(12);
        container(framed).style(style::boxed(style::now().edge2)).padding(14).width(Length::Fill).into()
    }
}

/// Fetches, opens and draws what the NFT with this data, in hex, shows, whose files are at `from`. One at a time: the program
/// apart cannot be written anew while it runs.
pub fn look(data: &str, from: &str) -> Option<Look> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let data = bytes(data)?;
    let mut maker = Maker::new(from)?;
    let mut apart = program()?.spawn().ok()?;
    let (mut to, mut said) = (apart.stdin.take()?, apart.stdout.take()?);
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(talk(&mut to, &mut said, &data, |name, most| maker.file(name, most)));
    });
    let look = told.recv_timeout(WAIT).ok().flatten();
    // It ends here whatever it is at.
    let _ = apart.kill();
    let _ = apart.wait();
    look
}

/// The program apart, to be started with no window, nothing in its surroundings and nowhere to write but to us. Windows
/// makes no connection for a program that has nothing in its surroundings, and this one needs none.
fn program() -> Option<Command> {
    let mut apart = Command::new(lowered(wallet::beside("null0z-picture").ok()?)?);
    apart.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env_clear();
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut apart, 0x0800_0000);
    Some(apart)
}

/// The program at `apart` where it has the fewest rights. Windows marks what is put into `LocalLow` as trusted less than the
/// person's own programs, and a program so marked can write to no file and look into no program that is not.
#[cfg(windows)]
fn lowered(apart: PathBuf) -> Option<PathBuf> {
    let mut low = std::env::var_os("LOCALAPPDATA")?;
    low.push("Low");
    let low = PathBuf::from(low).join("null0z");
    std::fs::create_dir_all(&low).ok()?;
    let at = low.join(apart.file_name()?);
    // Written anew each time: what lies there anyone may have changed.
    std::fs::copy(apart, &at).ok()?;
    Some(at)
}

#[cfg(not(windows))]
#[expect(clippy::unnecessary_wraps, reason = "on Windows it may fail")]
fn lowered(apart: PathBuf) -> Option<PathBuf> {
    Some(apart)
}

/// Says the NFT's data to the program apart, has `file` fetch what it asks for, and takes its answer: what it says is
/// believed no more than the files it was given.
fn talk(
    to: &mut impl Write,
    from: &mut impl Read,
    data: &[u8],
    mut file: impl FnMut(&str, usize) -> Option<Vec<u8>>,
) -> Option<Look> {
    to.write_all(&SIDE.to_le_bytes()).ok()?;
    let mut say = |bytes: &[u8]| {
        to.write_all(&u32::try_from(bytes.len()).unwrap_or(0).to_le_bytes()).ok()?;
        to.write_all(bytes).and_then(|()| to.flush()).ok()
    };
    say(data)?;
    for asked in 0..=FILES {
        let mut what = [0];
        from.read_exact(&mut what).ok()?;
        match &what {
            b"?" if asked < FILES => {
                let mut name = [0; 64];
                from.read_exact(&mut name).ok()?;
                let most = usize::try_from(number(from)?).ok()?.min(FILE);
                say(&file(&hex(&name), most).unwrap_or_default())?;
            }
            b"=" => return shown(from),
            _ => return None,
        }
    }
    None
}

/// The answer: the picture's width and height, its pixels and the card's words, each after its length.
fn shown(from: &mut impl Read) -> Option<Look> {
    let (width, height) = (number(from)?, number(from)?);
    (width.max(height) <= SIDE).then_some(())?;
    let all = (width * height * 4) as usize;
    let rgba = part(from, all).filter(|rgba| rgba.len() == all)?;
    let mut words = || String::from_utf8(part(from, WORDS)?).ok();
    let says = [words()?, words()?, words()?];
    Some(Look { picture: (all > 0).then(|| drawn(width, height, &rgba)), says })
}

fn number(from: &mut impl Read) -> Option<u32> {
    let mut number = [0; 4];
    from.read_exact(&mut number).ok()?;
    Some(u32::from_le_bytes(number))
}

/// The bytes that stand after their length, at most `most`.
fn part(from: &mut impl Read, most: usize) -> Option<Vec<u8>> {
    let long = usize::try_from(number(from)?).ok().filter(|long| *long <= most)?;
    let mut bytes = vec![0; long];
    from.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]).filter_map(|half| char::from_digit(half.into(), 16)).collect()
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let half = |at: &[u8]| std::str::from_utf8(at).ok().and_then(|at| u8::from_str_radix(at, 16).ok());
    hex.len().is_multiple_of(2).then(|| hex.as_bytes().chunks(2).map(half).collect())?
}

/// Pixels as the window takes a picture: a PNG written here, inside an SVG, the one kind its renderer opens.
fn drawn(width: u32, height: u32, rgba: &[u8]) -> Handle {
    let size = format!("width='{width}' height='{height}'");
    let png = base64(&png(width, height, rgba));
    let svg = "<svg xmlns='http://www.w3.org/2000/svg'";
    Handle::from_memory(format!("{svg} {size}><image {size} href='data:image/png;base64,{png}'/></svg>").into_bytes())
}

/// A PNG of these pixels, not packed smaller: it never leaves this program.
fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let rows: Vec<u8> = rgba.chunks(width as usize * 4).flat_map(|row| [&[0], row].concat()).collect();
    let (mut packed, mut sums) = (vec![0x78, 1], (1_u32, 0_u32));
    let mut parts = rows.chunks(usize::from(u16::MAX)).peekable();
    while let Some(part) = parts.next() {
        let long = u16::try_from(part.len()).unwrap_or(0);
        packed.push(u8::from(parts.peek().is_none()));
        packed.extend([long.to_le_bytes(), (!long).to_le_bytes()].concat());
        packed.extend(part);
    }
    for byte in &rows {
        sums.0 = (sums.0 + u32::from(*byte)) % 65_521;
        sums.1 = (sums.1 + sums.0) % 65_521;
    }
    packed.extend((sums.1 << 16 | sums.0).to_be_bytes());
    let chunk = |name: &[u8; 4], bytes: &[u8]| {
        let named = [name, bytes].concat();
        let long = u32::try_from(bytes.len()).unwrap_or(0).to_be_bytes();
        [&long[..], &named, &check(&named).to_be_bytes()].concat()
    };
    let head = [&width.to_be_bytes()[..], &height.to_be_bytes(), &[8, 6, 0, 0, 0]].concat();
    [&b"\x89PNG\r\n\x1a\n"[..], &chunk(b"IHDR", &head), &chunk(b"IDAT", &packed), &chunk(b"IEND", &[])].concat()
}

/// The check a PNG has after each part of it, CRC-32.
fn check(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 })
    })
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = (0..3).fold(0, |all, n| all << 8 | usize::from(three.get(n).copied().unwrap_or(0)));
        for n in 0..4 {
            text.push(if n <= three.len() { LETTERS[all >> (18 - 6 * n) & 63].into() } else { '=' });
        }
    }
    text
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A boat on the sea, 220 pixels wide and 190 high.
    pub fn boat() -> Look {
        let colour = |x: i32, y: i32| match (x, y) {
            _ if (132..154).contains(&y) && (x - 110).abs() < 74 - (y - 132) => [176, 74, 48, 255],
            _ if (34..128).contains(&y) && (106..110).contains(&x) => [92, 62, 44, 255],
            _ if (38..124).contains(&y) && x >= 112 && x - 112 < (y - 38) * 3 / 4 => [246, 240, 226, 255],
            _ if (52..124).contains(&y) && x < 104 && 104 - x < (y - 52) * 3 / 4 => [232, 178, 74, 255],
            _ if y > 146 => [38, 104, 148, 255],
            _ => [150, 204, 226, 255],
        };
        let rgba: Vec<u8> = (0..190).flat_map(|y| (0..220).flat_map(move |x| colour(x, y))).collect();
        let says = ["Boat 412", "Boats of the north shore", "A two-master with a yellow foresail."];
        Look { picture: Some(drawn(220, 190, &rgba)), says: says.map(str::to_owned) }
    }

    /// The boat, with the longest words a card may say.
    pub fn told() -> Look {
        let says = [
            "Boat ".repeat(13),
            "Shore ".repeat(10),
            ["The longest a card may say of a two-master, all of it told here."; 8].join("\n"),
        ];
        Look { says: says.map(|said| said.trim_end().to_owned()), ..boat() }
    }

    /// The answer of the program apart: a picture of `size` that has `rgba`, and three words.
    fn answer(size: (u32, u32), rgba: &[u8], words: [&[u8]; 3]) -> Vec<u8> {
        let mut answer = [&b"="[..], &size.0.to_le_bytes(), &size.1.to_le_bytes()].concat();
        for part in [rgba].into_iter().chain(words) {
            answer.extend([&u32::try_from(part.len()).unwrap().to_le_bytes(), part].concat());
        }
        answer
    }

    /// What comes of an NFT if the program apart says `said`, and what was fetched for it.
    fn talked(said: &[u8]) -> (Option<Look>, Vec<(String, usize)>) {
        let (mut heard, mut fetched) = (vec![], vec![]);
        let look = talk(&mut heard, &mut &said[..], &[7, 8], |name, most| {
            fetched.push((name.to_owned(), most));
            Some(vec![9; 3])
        });
        let first = [&SIDE.to_le_bytes()[..], &[2, 0, 0, 0, 7, 8]].concat();
        assert_eq!(heard, [first, [3, 0, 0, 0, 9, 9, 9].repeat(fetched.len())].concat());
        (look, fetched)
    }

    #[test]
    fn what_the_program_apart_asks_for_is_fetched_and_no_more() {
        let ask = |most: u32| [&b"?"[..], &[0xab; 64], &most.to_le_bytes()].concat();
        let words = [&b"Boat"[..], b"Boats", b""];
        let (look, fetched) = talked(&[ask(65_536), ask(u32::MAX), answer((1, 2), &[5; 8], words)].concat());
        let look = look.unwrap();
        assert_eq!((look.says, look.picture.is_some()), (["Boat", "Boats", ""].map(str::to_owned), true));
        assert_eq!(fetched, [("ab".repeat(64), 65_536), ("ab".repeat(64), FILE)]);
        let (look, fetched) = talked(&[ask(9).repeat(26), answer((0, 0), &[], words)].concat());
        assert!(look.is_some_and(|look| look.picture.is_none()) && fetched.len() == 26);
        let (look, fetched) = talked(&[ask(9).repeat(27), answer((0, 0), &[], words)].concat());
        assert!(look.is_none() && fetched.len() == 26, "a card can have us fetch 26 files");
    }

    #[test]
    fn an_answer_that_is_none_shows_nothing() {
        let words = [&b"Boat"[..], b"", b""];
        for (n, said) in [
            vec![],
            b"!".to_vec(),
            b"?abc".to_vec(),
            answer((1, 1), &[5; 8], words),
            answer((641, 1), &[5; 641 * 4], words),
            answer((u32::MAX, u32::MAX), &[], words),
            answer((1, 1), &[5; 4], [b"\xff", b"", b""]),
            answer((1, 1), &[5; 4], [&[b'n'; WORDS + 1], b"", b""]),
            [&b"="[..], &[1, 0, 0, 0, 1, 0, 0, 0], &u32::MAX.to_le_bytes()].concat(),
            answer((1, 1), &[5; 4], words)[..20].to_vec(),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(talked(&said).0.is_none(), "{n}");
        }
    }

    #[test]
    fn a_picture_that_came_after_the_wallet_locked_is_not_kept() {
        let mut pictures = Pictures::default();
        assert!(pictures.asks("05") && !pictures.asks("05"));
        pictures.had("05", None);
        assert!(matches!(pictures.of("05"), Some(Looked::Nothing)) && pictures.asks("05"), "it is asked for again");
        pictures.had("05", Some(boat()));
        assert!(pictures.small("05").is_some() && !pictures.asks("05"));
        pictures = Pictures::default();
        pictures.had("05", Some(boat()));
        assert!(pictures.of("05").is_none());
        for n in 0..=KEPT {
            assert!(pictures.asks(&n.to_string()));
        }
        assert!(pictures.0.len() == KEPT && pictures.of("0").is_none() && pictures.of("1").is_some());
    }

    /// The numbers of the standards' own texts: PNG's empty last part, RFC 4648 and RFC 1950's sum in a picture of one pixel.
    #[test]
    fn the_picture_is_written_as_any_reader_takes_it() {
        assert_eq!(check(b"IEND"), 0xae42_6082);
        for (bytes, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        let png = png(1, 1, &[1, 2, 3, 4]);
        assert_eq!(png[41..57], [0x78, 1, 1, 5, 0, 250, 255, 0, 1, 2, 3, 4, 0, 25, 0, 11]);
        assert_eq!((bytes("0aff"), bytes("0"), bytes("zz")), (Some(vec![10, 255]), None, None));
        assert_eq!(hex(&[10, 255]), "0aff");
    }

    /// An NFT's picture from a real server through the real program apart: `maker.py` serves both, at the place in
    /// `NULL0Z_SITE` under the authority in `NULL0Z_ROOT`, and says in `NULL0Z_NFTS` each NFT's data and what shows.
    #[test]
    #[ignore = "needs a maker's server and the program apart"]
    fn a_makers_files_show_as_they_should() {
        let nfts = std::fs::read_to_string(std::env::var("NULL0Z_NFTS").expect("the NFTs")).expect("read");
        for nft in nfts.lines() {
            let [what, data, shows] = nft.split('\t').collect::<Vec<_>>()[..] else { panic!("three parts: {nft}") };
            let from = std::time::Instant::now();
            let look = look(data, "https://files.example/boats/");
            let is = look.map_or("nothing", |look| if look.picture.is_some() { "picture" } else { "words" });
            println!("{what}: {is} after {} ms", from.elapsed().as_millis());
            assert!(shows.starts_with(is), "{what}: {is}, not {shows}");
        }
    }
}
