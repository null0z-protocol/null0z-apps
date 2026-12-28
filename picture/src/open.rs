//! Opens a picture a stranger made: a PNG, a JPEG or a WebP. Its header is read first, by the coin's own reader, and one
//! wider or higher than 2,048 pixels is never opened. Of one that moves the first picture is taken.

use nft::{Picture, Pixels, SIDE};
use std::io::Cursor;
use std::sync::mpsc;
use std::time::Duration;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// How long one picture may take: a small file can ask for minutes of work.
const WAIT: Duration = Duration::from_secs(2);
/// Most bytes a reader may take for itself: four times the pixels of the largest picture.
const ROOM: usize = 1 << 26;
/// Most passes a JPEG makes over itself. Encoders make about ten.
const PASSES: usize = 64;

/// The pixels of the picture in `file`, or `None` for one no wallet shows. It is opened on a thread of its own, so that a
/// reader that takes too long or comes to an end by a fault costs this picture alone.
pub fn open(file: &[u8]) -> Option<Pixels> {
    let is = nft::picture(file)?;
    let (file, (to, from)) = (file.to_vec(), mpsc::channel());
    std::thread::spawn(move || to.send(pixels(&file, &is)));
    from.recv_timeout(WAIT).ok()?
}

fn pixels(file: &[u8], is: &Picture) -> Option<Pixels> {
    let size = (is.width, is.height);
    let rows = match is.kind {
        "image/png" => png(file, size),
        "image/jpeg" => jpeg(file, size),
        _ => webp(file, size),
    }?;
    let all = is.width as usize * is.height as usize;
    let rgba = match (rows.len() / all, rows.len() % all) {
        (1, 0) => rows.iter().flat_map(|grey| [*grey, *grey, *grey, 255]).collect(),
        (2, 0) => rows.as_chunks::<2>().0.iter().flat_map(|[grey, is]| [*grey, *grey, *grey, *is]).collect(),
        (3, 0) => rows.as_chunks::<3>().0.iter().flat_map(|[red, green, blue]| [*red, *green, *blue, 255]).collect(),
        _ => rows,
    };
    Pixels::new(is.width, is.height, rgba)
}

/// The rows of a PNG, one to four bytes a pixel.
fn png(file: &[u8], size: (u32, u32)) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new_with_limits(file, png::Limits { bytes: ROOM });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().ok().filter(|reader| reader.info().size() == size)?;
    let mut rows = vec![0; reader.output_buffer_size()];
    let first = reader.next_frame(&mut rows).ok()?;
    rows.truncate(first.buffer_size());
    ((first.width, first.height) == size).then_some(rows)
}

/// The rows of a JPEG, one byte a pixel of one without colours and three of any other.
fn jpeg(file: &[u8], size: (u32, u32)) -> Option<Vec<u8>> {
    let options = DecoderOptions::new_safe().set_max_width(SIDE as usize).set_max_height(SIDE as usize);
    let options = options.jpeg_set_max_scans(PASSES).jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(file, options);
    decoder.decode_headers().ok()?;
    if decoder.get_input_colorspace()? == ColorSpace::Luma {
        decoder.set_options(options.jpeg_set_out_colorspace(ColorSpace::Luma));
    }
    let same = decoder.dimensions()? == (size.0 as usize, size.1 as usize);
    same.then(|| decoder.decode().ok())?
}

/// The rows of a WebP, three bytes a pixel, or four if it is partly clear.
fn webp(file: &[u8], size: (u32, u32)) -> Option<Vec<u8>> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(file)).ok()?;
    decoder.set_memory_limit(ROOM);
    let mut rows = vec![0; decoder.output_buffer_size().filter(|_| decoder.dimensions() == size)?];
    decoder.read_image(&mut rows).ok()?;
    Some(rows)
}

/// `picture` with neither side above `side`: each pixel is the mean of those it stands for.
pub fn within(picture: Pixels, side: u32) -> Option<Pixels> {
    let (width, height) = picture.size();
    let long = width.max(height);
    if long <= side {
        return Some(picture);
    }
    let less = |of: u32| (u64::from(of) * u64::from(side) / u64::from(long)).max(1);
    let (across, down) = (less(width), less(height));
    // The columns or rows `n` of `to` stands for, of `of` there are: at least one, since there are more of them.
    let span = |n: u64, to: u64, of: u32| (n * u64::from(of) / to)..((n + 1) * u64::from(of) / to);
    let mut rgba = Vec::new();
    for y in 0..down {
        for x in 0..across {
            let (mut colours, mut solid, mut count) = ([0; 3], 0, 0);
            for v in span(y, down, height) {
                for u in span(x, across, width) {
                    let from = usize::try_from((v * u64::from(width) + u) * 4).ok()?;
                    let [red, green, blue, is] = picture.rgba().get(from..from + 4)?.try_into().ok()?;
                    for (sum, of) in colours.iter_mut().zip([red, green, blue]) {
                        *sum += u64::from(of) * u64::from(is);
                    }
                    solid += u64::from(is);
                    count += 1;
                }
            }
            rgba.extend(colours.map(|sum| mean(sum, solid)));
            rgba.push(mean(solid, count));
        }
    }
    Pixels::new(u32::try_from(across).ok()?, u32::try_from(down).ok()?, rgba)
}

/// `sum` by `count`, to the nearest, and 0 for none.
fn mean(sum: u64, count: u64) -> u8 {
    u8::try_from((sum + count / 2) / count.max(1)).unwrap_or(u8::MAX)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A PNG of `width` by `height` pixels, each as `of` says for its place.
    pub fn png(width: u32, height: u32, of: impl Fn(u8, u8) -> [u8; 4]) -> Vec<u8> {
        let byte = |at: u32| u8::try_from(at % 256).unwrap();
        let rgba: Vec<u8> =
            (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| of(byte(x), byte(y))).collect();
        written((width, height), png::ColorType::Rgba, &rgba)
    }

    fn written((width, height): (u32, u32), colours: png::ColorType, rows: &[u8]) -> Vec<u8> {
        let mut file = vec![];
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(colours);
        encoder.write_header().unwrap().write_image_data(rows).unwrap();
        file
    }

    /// Numbers with no order in them, the same each time.
    struct Drawn(u64);

    impl Drawn {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    /// A PNG of `side` by `side` pixels that packs no smaller than they are.
    pub fn noise(side: u32, from: u64) -> Vec<u8> {
        let mut drawn = Drawn(from + 1);
        let rows: Vec<u8> = (0..side * side * 4).map(|_| drawn.next().to_le_bytes()[3]).collect();
        written((side, side), png::ColorType::Rgba, &rows)
    }

    /// One picture, 24 by 16 pixels, in every form (made by Pillow 12.3.0, tests/make.py): red grows to the right by 10 a
    /// pixel, green downwards by 15, and blue is 40.
    const FILES: [(&str, &[u8], i32); 13] = [
        ("png", include_bytes!("../tests/rgb.png"), 0),
        ("png of 256 colours", include_bytes!("../tests/palette.png"), 40),
        ("png of 16 bits, in seven passes", include_bytes!("../tests/deep.png"), 0),
        ("png that moves", include_bytes!("../tests/moves.png"), 0),
        ("jpeg", include_bytes!("../tests/rgb.jpg"), 12),
        ("jpeg in passes", include_bytes!("../tests/passes.jpg"), 12),
        ("jpeg for print", include_bytes!("../tests/print.jpg"), 12),
        ("webp", include_bytes!("../tests/lossy.webp"), 16),
        ("webp without loss", include_bytes!("../tests/exact.webp"), 0),
        ("webp that moves", include_bytes!("../tests/moves.webp"), 0),
        ("grey png", include_bytes!("../tests/grey.png"), 0),
        ("grey jpeg", include_bytes!("../tests/grey.jpg"), 12),
        ("half clear webp", include_bytes!("../tests/clear.webp"), 0),
    ];

    #[test]
    fn each_kind_of_picture_opens_to_the_same_pixels() {
        for (kind, file, off) in FILES {
            let picture = open(file).unwrap_or_else(|| panic!("{kind} opens"));
            assert_eq!(picture.size(), (24, 16), "{kind}");
            for (at, is) in picture.rgba().as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i32::try_from(at % 24).unwrap(), i32::try_from(at / 24).unwrap());
                let grey = kind.starts_with("grey");
                let solid = if kind.starts_with("half") && x >= 12 { 128 } else { 255 };
                let of = if grey { [x * 10; 3] } else { [x * 10, y * 15, 40] };
                for (is, of) in is.iter().zip(of.into_iter().chain([solid])) {
                    assert!((i32::from(*is) - of).abs() <= off, "{kind} at {x}, {y}: {is}, not {of}");
                }
            }
        }
    }

    #[test]
    fn a_picture_that_would_open_to_a_huge_one_is_not_opened() {
        // 30,000 pixels a side in 110 kB; the same with a header that says 16; one with a frame of 16,383 a side in it.
        let rows = vec![0; 30_000 * 3_750];
        let mut huge = vec![];
        let mut encoder = png::Encoder::new(&mut huge, 30_000, 30_000);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::One);
        encoder.write_header().unwrap().write_image_data(&rows).unwrap();
        assert!(huge.len() < nft::FILE && open(&huge).is_none(), "{} bytes", huge.len());
        let mut lies = huge.clone();
        for at in [16, 20] {
            lies[at..at + 4].copy_from_slice(&16_u32.to_be_bytes());
        }
        assert!(open(&lies).is_none(), "and its check is wrong");
        let mut moves = FILES[9].1.to_vec();
        let at = moves.windows(4).position(|name| name == b"VP8L").unwrap() + 9;
        moves[at..at + 4].copy_from_slice(&[0xff, 0xff, 0xff, 0x0f]);
        assert!(open(&moves).is_none());
        assert!(open(&png(2_049, 1, |_, _| [0; 4])).is_none() && open(&png(2_048, 1, |_, _| [0; 4])).is_some());
        for page in [&b""[..], b"<svg/>", b"<html>", b"GIF89a", b"BM", &huge[..40]] {
            assert!(open(page).is_none());
        }
    }

    /// Changes each file at random and opens what comes of it, 2,000 times or as many as `CHANGED` says. A reader that ends by
    /// a fault or takes too long costs that picture, which is what is counted; one that ends the program fails here.
    #[test]
    fn a_broken_picture_costs_nothing_but_itself() {
        let times = std::env::var("CHANGED").map_or(2_000, |times| times.parse().unwrap());
        let mut drawn = Drawn(20_261_226);
        for (kind, file, _) in FILES {
            let (mut opened, mut longest) = (0, Duration::ZERO);
            for _ in 0..times {
                let mut file = file.to_vec();
                for _ in 0..=drawn.next() % 4 {
                    let at = usize::try_from(drawn.next() % u64::try_from(file.len()).unwrap()).unwrap();
                    match drawn.next() % 8 {
                        0 => file.truncate(at.max(1)),
                        1 => file.insert(at, drawn.next().to_le_bytes()[0]),
                        2 if file.len() > 1 => drop(file.remove(at)),
                        _ => file[at] = drawn.next().to_le_bytes()[0],
                    }
                }
                let from = std::time::Instant::now();
                let picture = open(&file);
                longest = longest.max(from.elapsed());
                opened += u32::from(picture.is_some());
            }
            println!("{kind}: {opened} of {times} opened, the longest {} ms", longest.as_millis());
            assert!(longest < WAIT, "{kind} took {longest:?}");
        }
    }

    #[test]
    fn a_picture_is_made_smaller_by_the_mean_of_its_pixels() {
        let picture =
            open(&png(4, 2, |x, _| if x < 2 { [200, 0, 0, 255] } else { [0, 100, 0, if x == 2 { 255 } else { 0 }] }));
        let small = within(picture.clone().unwrap(), 2).unwrap();
        assert_eq!(
            (small.size(), small.rgba()),
            ((2, 1), &[200, 0, 0, 255, 0, 100, 0, 128][..]),
            "what is clear has no colour"
        );
        assert_eq!(within(picture.clone().unwrap(), 4), picture);
        assert_eq!(within(picture.clone().unwrap(), 3).unwrap().size(), (3, 1));
        assert_eq!(within(open(&png(2_000, 1, |_, _| [9; 4])).unwrap(), 512).unwrap().size(), (512, 1));
        assert_eq!(within(picture.unwrap(), 0).unwrap().size(), (1, 1));
    }
}
