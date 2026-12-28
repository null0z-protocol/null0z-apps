//! What is shown of an NFT, and every limit there is for a stranger's files (the coin's docs/nfts.md): the bytes of the card,
//! of each table and of all together, of each picture and of all that are drawn, the layers, and each file's name against its
//! bytes. A drawing that passes one, or has a file that cannot be had, is not drawn, and the card's `image` stands in its
//! place: never a part of a drawing. It counts among the pictures, so at most 26 files are asked for, a card, 8 tables, 16
//! pictures and the image, and all the pictures had are within the limit of a drawing's.

use crate::open::{open, within};
use nft::{CARD, Canvas, Card, Drawing, FILE, Form, PICTURES, Pixels, TABLE, TOLD, Table};
use std::collections::BTreeMap;

/// Most characters and most lines of a description that are shown.
const SAID: (usize, usize) = (600, 8);

/// The name of a file.
type Name = [u8; 64];

/// What is shown of an NFT.
#[derive(Debug)]
pub struct Shown {
    /// Its picture, if one can be had.
    pub picture: Option<Pixels>,
    /// What the card calls it.
    pub name: String,
    /// The collection the card says it is of, or nothing.
    pub collection: String,
    /// More the card says of it, or nothing.
    pub description: String,
}

/// What is shown of the NFT that says `data`, its picture at most `side` pixels wide and high; or `None` without its card.
/// `file` gives the file of a name, of at most so many bytes, or nothing.
pub fn shown(data: &[u8], side: u32, mut file: impl FnMut(&Name, usize) -> Option<Vec<u8>>) -> Option<Shown> {
    let (form, _) = Form::read(data)?;
    let mut ask = |name: &Name, most: usize| {
        let file = if most > 0 { file(name, most)? } else { return None };
        (file.len() <= most && nft::name(&file).as_ref() == Some(name)).then_some(file)
    };
    let card = Card::read(&ask(&form.card, CARD)?)?;
    let mut had = Pictures::default();
    let drawn = card.drawing.as_ref().and_then(|drawing| drawn(drawing, data, &mut had, &mut ask));
    let picture = drawn.or_else(|| open(had.of(&card.image, &mut ask)?)).and_then(|picture| within(picture, side));
    let description = card.description.lines().filter(|line| !line.trim().is_empty()).take(SAID.1);
    let description = description.collect::<Vec<_>>().join("\n").chars().take(SAID.0).collect();
    Some(Shown { picture, name: card.name, collection: card.collection, description })
}

/// The pictures had for one NFT, each asked for once: together they have at most [`PICTURES`] bytes.
#[derive(Default)]
struct Pictures {
    files: BTreeMap<Name, Vec<u8>>,
    long: usize,
}

impl Pictures {
    fn of(&mut self, name: &Name, ask: &mut impl FnMut(&Name, usize) -> Option<Vec<u8>>) -> Option<&[u8]> {
        if !self.files.contains_key(name) {
            let file = ask(name, FILE.min(PICTURES - self.long))?;
            self.long += file.len();
            self.files.insert(*name, file);
        }
        self.files.get(name).map(Vec::as_slice)
    }
}

/// The drawing, if all it takes can be had within the limits.
fn drawn(
    drawing: &Drawing,
    data: &[u8],
    had: &mut Pictures,
    ask: &mut impl FnMut(&Name, usize) -> Option<Vec<u8>>,
) -> Option<Pixels> {
    let (mut tables, mut told) = (vec![], 0);
    for name in &drawing.tables {
        let file = ask(name, TABLE.min(TOLD - told))?;
        told += file.len();
        tables.push(Table::read(&file)?);
    }
    let layers = drawing.shows(data, &tables)?;
    // All of them first: nothing is opened for a drawing that cannot be had whole.
    layers.iter().try_for_each(|(name, _)| had.of(name, ask).map(|_| ()))?;
    // One picture is open at a time: sixteen of the largest would take 256 MB.
    let mut canvas = Canvas::new(drawing.size)?;
    layers.iter().try_for_each(|(name, place)| canvas.lay(&open(had.of(name, ask)?)?, *place))?;
    canvas.pixels()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::open::tests::{noise, png};
    use std::fmt::Write;

    /// Whoever made an NFT: the files at their address, by name.
    #[derive(Default)]
    pub struct Maker {
        /// The files there are.
        pub files: BTreeMap<Name, Vec<u8>>,
    }

    impl Maker {
        /// Puts a file there and gives its name.
        pub fn has(&mut self, file: Vec<u8>) -> Name {
            let name = nft::name(&file).unwrap();
            self.files.insert(name, file);
            name
        }

        /// What is shown of it, and the names asked for with the most bytes each may have.
        fn shows(&self, data: &[u8]) -> (Option<Shown>, Vec<(Name, usize)>) {
            let mut asked = vec![];
            let file = |name: &Name, most: usize| {
                asked.push((*name, most));
                self.files.get(name).cloned()
            };
            (shown(data, 512, file), asked)
        }
    }

    /// The data of an NFT with this card, and the bytes 0 and 1 of the issuer's own.
    pub fn data(card: &Name) -> Vec<u8> {
        Form { kind: 0, number: 7, card: *card, from: String::new() }.data(&[0, 1]).unwrap()
    }

    fn hex(name: &Name) -> String {
        name.iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap();
            hex
        })
    }

    /// A card with this picture and more fields, each after a comma.
    pub fn card(name: &str, image: &Name, more: &str) -> Vec<u8> {
        format!(r#"{{"name":"{name}","image":"{}"{more}}}"#, hex(image)).into_bytes()
    }

    /// One colour, `side` pixels wide and high.
    fn flat(side: u32, colour: [u8; 3]) -> Vec<u8> {
        png(side, side, |_, _| [colour[0], colour[1], colour[2], 255])
    }

    /// A drawing of 4 by 4 pixels with these tables and layers of the first own byte, 0, each a picture at its own size.
    fn drawing(tables: &[Name], layers: &[Name]) -> String {
        let tables = tables.iter().map(|name| format!("\"{}\"", hex(name))).collect::<Vec<_>>().join(",");
        let each = |of: &dyn Fn(usize, &Name) -> String| {
            layers.iter().enumerate().map(|(n, name)| of(n, name)).collect::<Vec<_>>().join(",")
        };
        let (of, pictures, places) = (
            each(&|n, _| format!(r#"{{"of":"{n}","bytes":[74]}}"#)),
            each(&|n, name| format!(r#""{n}":{{"00":"{}"}}"#, hex(name))),
            each(&|n, _| format!(r#""{n}":{{"00":[100000,0,0,100000,0,0]}}"#)),
        );
        format!(
            r#","drawing":{{"size":[4,4],"tables":[{tables}],"layers":[{of}],"pictures":{{{pictures}}},"places":{{{places}}}}}"#
        )
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn colour(shown: Option<&Shown>) -> Option<[u8; 4]> {
        shown?.picture.as_ref()?.rgba().first_chunk().copied()
    }

    #[test]
    fn the_drawing_is_shown_and_each_file_asked_for_once() {
        let mut maker = Maker::default();
        let (image, below, over) = (
            maker.has(flat(3, [255, 0, 0])),
            maker.has(flat(4, [0, 255, 0])),
            maker.has(png(4, 4, |x, _| [0, 0, 255, if x < 2 { 255 } else { 0 }])),
        );
        let card = card("Boat", &image, &drawing(&[], &[below, over, below, over]));
        let named = maker.has(card);
        let (shown, asked) = maker.shows(&data(&named));
        let shown = shown.unwrap();
        let picture = shown.picture.unwrap();
        assert_eq!((shown.name.as_str(), picture.size()), ("Boat", (4, 4)));
        assert_eq!((&picture.rgba()[..4], &picture.rgba()[8..12]), (&BLUE[..], &[0, 255, 0, 255][..]));
        let long = maker.files[&below].len();
        assert_eq!(asked, [(named, CARD), (below, FILE), (over, FILE.min(PICTURES - long))], "and never the image");
    }

    #[test]
    fn what_passes_a_limit_or_cannot_be_had_leaves_the_image() {
        let mut maker = Maker::default();
        let (image, layer) = (maker.has(flat(3, [255, 0, 0])), maker.has(flat(4, [0, 0, 255])));
        let colour_of = |maker: &mut Maker, more: String| {
            let named = maker.has(card("Boat", &image, &more));
            let (shown, asked) = maker.shows(&data(&named));
            assert!(asked.len() <= 26, "{} files", asked.len());
            (colour(shown.as_ref()), asked.len())
        };
        assert_eq!(colour_of(&mut maker, drawing(&[], &[layer; 16])), (Some(BLUE), 2), "sixteen layers, one file");

        // A layer whose file is not there, is no picture, or is another file than its name says.
        assert_eq!(colour_of(&mut maker, drawing(&[], &[layer, [9; 64]])), (Some(RED), 4));
        let page = maker.has(b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec());
        assert_eq!(colour_of(&mut maker, drawing(&[], &[layer, page])), (Some(RED), 4));
        maker.files.insert([8; 64], flat(4, [0, 0, 255]));
        assert_eq!(colour_of(&mut maker, drawing(&[], &[[8; 64]])), (Some(RED), 3), "a wrong hash");

        // Tables: one too long, eight that are too long together, one that is none, and more than eight.
        let table = |long: usize, n: usize| {
            let of = r#"{"pictures":{"9":{}},"n":""#;
            format!("{of}{}{n}\"}}", "x".repeat(long - of.len() - 3)).into_bytes()
        };
        let quarter: Vec<_> = (0..5).map(|n| maker.has(table(TABLE, n))).collect();
        assert_eq!(colour_of(&mut maker, drawing(&quarter[..4], &[layer])), (Some(BLUE), 6), "exactly 1 MiB");
        assert_eq!(colour_of(&mut maker, drawing(&quarter, &[layer])), (Some(RED), 6), "the fifth is not asked for");
        assert_eq!(colour_of(&mut maker, drawing(&[quarter[0]; 5], &[layer])), (Some(RED), 6), "one counts each time");
        let long = maker.has(table(TABLE + 1, 5));
        assert_eq!(colour_of(&mut maker, drawing(&[long], &[layer])), (Some(RED), 3));
        let bad = maker.has(br#"{"pictures":{"0":{"0":"00"}}}"#.to_vec());
        assert_eq!(colour_of(&mut maker, drawing(&[bad], &[layer])), (Some(RED), 3));
        let small: Vec<_> = (0..9).map(|n| maker.has(table(64, n))).collect();
        assert_eq!(colour_of(&mut maker, drawing(&small[..8], &[layer])), (Some(BLUE), 10));

        // Nine pictures of a little under 1 MiB are over 8 MiB together.
        let much: Vec<_> = (0..9).map(|n| maker.has(noise(500, n))).collect();
        let bytes = maker.files[&much[0]].len();
        assert!(bytes > 990_000 && bytes <= FILE, "{bytes}");
        assert_eq!(colour_of(&mut maker, drawing(&[], &much)), (Some(RED), 11), "the ninth would pass 8 MiB");

        // The image counts among them: one that no longer fits is not shown, one that is a layer too is had already.
        let named = maker.has(card("Boat", &much[8], &drawing(&[], &[&much[..8], &[[9; 64]]].concat())));
        let (shown, asked) = maker.shows(&data(&named));
        assert_eq!((shown.unwrap().picture.is_none(), asked.len()), (true, 11));
        let eight: usize = much[..8].iter().map(|name| maker.files[name].len()).sum();
        assert_eq!(asked[10], (much[8], PICTURES - eight), "of what the eight leave");
        let named = maker.has(card("Boat", &layer, &drawing(&[], &[layer, [9; 64]])));
        let (shown, asked) = maker.shows(&data(&named));
        assert_eq!((colour(shown.as_ref()), asked.len()), (Some(BLUE), 3));

        // The most there can be: a card, 8 tables, 16 pictures of which the last is not there, and the image.
        let mut all: Vec<_> = (0..15).map(|n| maker.has(flat(4, [n, 0, 255]))).collect();
        all.push([9; 64]);
        assert_eq!(colour_of(&mut maker, drawing(&small[..8], &all)), (Some(RED), 26));
    }

    #[test]
    fn a_card_no_wallet_reads_shows_nothing() {
        let mut maker = Maker::default();
        let (image, layer) = (maker.has(flat(3, [255, 0, 0])), maker.has(flat(4, [0, 0, 255])));
        let nine = (0..9_u8).map(|n| [n; 64]).collect::<Vec<_>>();
        let cards = [
            b"{".to_vec(),
            b"".to_vec(),
            b"\xff\xfe".to_vec(),
            br#"{"name":"Boat"}"#.to_vec(),
            card("Boat", &image, r#","name":"Ship""#),
            card("Boat", &image, &format!(r#","x":"{}""#, "x".repeat(CARD))),
            card("Boat", &image, &format!(r#","x":{}{}"#, "[".repeat(20_000), "]".repeat(20_000))),
            card("Boat", &image, &drawing(&[], &[layer; 17])),
            card("Boat", &image, &drawing(&nine, &[layer])),
            card("Boat", &image, &drawing(&[], &[layer]).replace("[4,4]", "[1025,4]")),
        ];
        for (n, file) in cards.into_iter().enumerate() {
            let named = if file.is_empty() { [0; 64] } else { maker.has(file) };
            let (shown, asked) = maker.shows(&data(&named));
            assert_eq!((shown.is_none(), asked.len()), (true, 1), "{n}");
        }
        assert!(shown(b"", 512, |_, _| None).is_none() && shown(&[7; 1_024], 512, |_, _| None).is_none());
    }

    #[test]
    fn the_words_are_cut_and_a_card_without_its_picture_keeps_them() {
        let mut maker = Maker::default();
        let more = format!(r#","collection":"Boats","description":"{}""#, "a line\\n\\n".repeat(400));
        let named = maker.has(card(&"n".repeat(90), &[3; 64], &more));
        let shown = maker.shows(&data(&named)).0.unwrap();
        assert_eq!((shown.name.len(), shown.collection.as_str(), shown.picture), (64, "Boats", None));
        assert_eq!(shown.description, ["a line"; 8].join("\n"));
        let named = maker.has(card("Boat", &[3; 64], &format!(r#","description":"{}""#, "é".repeat(700))));
        assert_eq!(maker.shows(&data(&named)).0.unwrap().description.chars().count(), 600);
    }
}
