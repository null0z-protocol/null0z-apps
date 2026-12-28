//! Shows an NFT for the wallet's app, as a program apart: its card, its tables and its pictures are a stranger's files, so
//! they are read, opened and drawn here, where no word, key or passphrase ever is (the coin's docs/nfts.md has the form).
//! It opens no file and no connection. The app says on the standard input what the NFT's data is, this program asks on its
//! standard output for one file after another by its name, the app fetches each, and the last answer is the picture, as
//! pixels, and the card's words.
//!
//! | From | What |
//! |---|---|
//! | the app | the most pixels wide or high it shows, then the NFT's data |
//! | this program | `?`, a file's name of 64 bytes, and the most bytes it may have |
//! | the app | the file, or one of no bytes if it cannot be had |
//! | this program | at the end `=`, the picture's width and height, the picture, the name, the collection, the description |
//!
//! A number is 4 bytes, the lowest first, and what has no fixed length stands after a number that says it. The picture has
//! red, green, blue and how solid it is for each pixel, and is of no bytes, 0 wide and 0 high, if there is none to show.
//! Without a card the program ends and has said nothing.

mod open;
mod shown;

use std::io::{self, Read, Write};

/// Most bytes of an NFT's data.
const DATA: usize = 1_024;

fn main() -> io::Result<()> {
    answer(&mut io::stdin().lock(), &mut io::stdout().lock())
}

/// Reads what the NFT's data is, asks for its files and answers what is shown.
fn answer(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let side = number(from)?;
    let data = bytes(from, DATA)?;
    let ask = |name: &[u8; 64], most: usize| {
        to.write_all(&[b"?", &name[..], &long(most)].concat()).and_then(|()| to.flush()).ok()?;
        bytes(from, most).ok()
    };
    let Some(shown) = shown::shown(&data, side, ask) else { return Ok(()) };
    let ((width, height), rgba) = shown.picture.as_ref().map_or(((0, 0), &[][..]), |is| (is.size(), is.rgba()));
    to.write_all(&[b"=", &width.to_le_bytes()[..], &height.to_le_bytes()].concat())?;
    for part in [rgba, shown.name.as_bytes(), shown.collection.as_bytes(), shown.description.as_bytes()] {
        to.write_all(&long(part.len()))?;
        to.write_all(part)?;
    }
    to.flush()
}

fn number(from: &mut impl Read) -> io::Result<u32> {
    let mut number = [0; 4];
    from.read_exact(&mut number)?;
    Ok(u32::from_le_bytes(number))
}

/// The bytes that stand after their length, at most `most`.
fn bytes(from: &mut impl Read, most: usize) -> io::Result<Vec<u8>> {
    let long = usize::try_from(number(from)?).ok().filter(|long| *long <= most).ok_or(io::ErrorKind::InvalidData)?;
    let mut bytes = vec![0; long];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

/// A length as it is said: nothing here has more bytes than a picture of 2,048 by 2,048 pixels.
fn long(long: usize) -> [u8; 4] {
    u32::try_from(long).unwrap_or(u32::MAX).to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::tests::{Maker, card, data};

    #[test]
    fn the_files_are_asked_for_by_name_and_the_picture_is_the_last_answer() {
        let mut maker = Maker::default();
        let boat = maker.has(open::tests::png(4, 2, |x, y| [x * 9, y * 9, 7, 255]));
        let card = maker.has(card("Boat", &boat, ""));
        let data = data(&card);
        let mut said = [&512_u32.to_le_bytes()[..], &long(data.len()), &data].concat();
        for name in [&card, &boat] {
            said.extend([&long(maker.files[name].len())[..], &maker.files[name]].concat());
        }
        let mut heard = vec![];
        answer(&mut &said[..], &mut heard).unwrap();
        let picture = open::open(&maker.files[&boat]).unwrap();
        let asked = |name: &[u8], most: u32| [b"?", name, &most.to_le_bytes()].concat();
        let shows =
            [&b"="[..], &[4, 0, 0, 0, 2, 0, 0, 0], &long(32), picture.rgba(), &long(4), b"Boat", &[0; 8]].concat();
        assert_eq!(heard, [asked(&card, 65_536), asked(&boat, 1_048_576), shows].concat());

        // Neither a file longer than was asked for nor an app that is gone gets anything out of it.
        let mut heard = vec![];
        let long = [&512_u32.to_le_bytes()[..], &long(data.len()), &data, &65_537_u32.to_le_bytes(), &vec![0; 65_537]];
        answer(&mut &long.concat()[..], &mut heard).unwrap();
        assert_eq!(heard, asked(&card, 65_536));
        assert!(answer(&mut &said[..9], &mut vec![]).is_err());
        assert!(answer(&mut &[&[0; 4][..], &1_025_u32.to_le_bytes(), &[0; 1_025]].concat()[..], &mut vec![]).is_err());
    }
}
