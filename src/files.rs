//! An NFT's files, fetched from the address its maker gave (the coin's docs/nfts.md): over HTTPS alone, from one place on
//! the internet and none in a home's own network, with no cookie and nothing said of where we come from, and no redirect
//! followed. No more is read than a file may have, nor for longer than all of them may take. Whoever has that address
//! learns that someone at this computer's looks at the NFT, so nothing is fetched but what the person opens.

use crate::site;
use rustls::{ClientConnection, StreamOwned};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// How long all the files of one NFT may take.
const WAIT: Duration = Duration::from_secs(45);
/// How long one place may take to answer at all.
const CONNECT: Duration = Duration::from_secs(10);
/// The most read of what stands before a file.
const HEAD: u64 = 1 << 14;

/// Where a maker keeps the files of an NFT.
pub struct Maker {
    host: String,
    /// What a file's name comes after.
    path: String,
    /// The one place asked: the name is looked up once.
    at: SocketAddr,
    until: Instant,
    /// The link the last file came over, if it can be asked again.
    link: Option<Link>,
}

type Link = BufReader<StreamOwned<ClientConnection, Timed>>;

impl Maker {
    /// The maker's address `from`, `https://`, a site and a path that ends with a slash, once it answers.
    pub fn new(from: &str) -> Option<Self> {
        let (host, path) = from.strip_prefix("https://")?.split_once('/')?;
        let until = Instant::now() + WAIT;
        let (at, tcp) = places(host)?.into_iter().find_map(|at| Some((at, reached(&at, until)?)))?;
        let mut maker = Self { host: host.to_owned(), path: format!("/{path}"), at, until, link: None };
        maker.link = maker.linked(tcp);
        Some(maker)
    }

    fn linked(&self, tcp: TcpStream) -> Option<Link> {
        Some(BufReader::new(StreamOwned::new(site::secured(&self.host)?, Timed { tcp, until: self.until })))
    }

    /// The file of this name, if there is one of at most `most` bytes. Whether it is the right one its name says, to the
    /// program that takes it.
    pub fn file(&mut self, name: &str, most: usize) -> Option<Vec<u8>> {
        // A link that was asked before may have ended since: then once more, over a new one.
        let mut tries = usize::from(self.link.is_some()) + 1;
        loop {
            let mut link = match self.link.take() {
                Some(link) => link,
                None => self.linked(reached(&self.at, self.until)?)?,
            };
            tries -= 1;
            match asked(&mut link, &self.host, &format!("{}{name}", self.path), most) {
                Ok((file, stays)) => {
                    self.link = stays.then_some(link);
                    return file;
                }
                Err(_) if tries > 0 => {}
                Err(_) => return None,
            }
        }
    }
}

/// The place `at`, if it answers while there is time: a name can have any number of places that never do.
fn reached(at: &SocketAddr, until: Instant) -> Option<TcpStream> {
    let left = until.saturating_duration_since(Instant::now());
    TcpStream::connect_timeout(at, CONNECT.min(left)).ok()
}

/// A connection that ends when the time for all the files is over, however slowly something still comes.
struct Timed {
    tcp: TcpStream,
    until: Instant,
}

impl Timed {
    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(ErrorKind::TimedOut.into()) } else { Ok(Some(left)) }
    }
}

impl Read for Timed {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.tcp.set_read_timeout(self.left()?)?;
        self.tcp.read(into)
    }
}

impl Write for Timed {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.tcp.set_write_timeout(self.left()?)?;
        self.tcp.write(from)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

/// Where the site named `host` is, port 443, on the internet alone. A test's site is where `NULL0Z_SITE` says.
fn places(host: &str) -> Option<Vec<SocketAddr>> {
    #[cfg(test)]
    if let Ok(site) = std::env::var("NULL0Z_SITE") {
        return site.parse().ok().map(|at| vec![at]);
    }
    Some((host, 443).to_socket_addrs().ok()?.filter(|at| outside(at.ip())).collect())
}

/// Whether `at` is on the internet. A name anyone may have chosen can also lead to this computer, to the router of its home
/// or to a machine beside it, which take a request from inside for one of the person's own.
fn outside(at: IpAddr) -> bool {
    match at {
        IpAddr::V4(at) => {
            let [a, b, c, _] = at.octets();
            let kept = matches!(
                (a, b, c),
                (0 | 10 | 127 | 224.., ..)
                    | (100, 64..=127, _)
                    | (169, 254, _)
                    | (172, 16..=31, _)
                    | (192, 168, _)
                    | (192, 0, 0 | 2)
                    | (192, 88, 99)
                    | (198, 18 | 19, _)
                    | (198, 51, 100)
                    | (203, 0, 113)
            );
            !kept
        }
        IpAddr::V6(at) => match at.segments() {
            // Where a network has no IPv4 of its own, the IPv4 address stands in the last two.
            [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
                outside(Ipv4Addr::from(u32::from(high) << 16 | u32::from(low)).into())
            }
            // Those that carry an IPv4 address in the middle, and those of examples.
            [0x2001, 0 | 0xdb8, ..] | [0x2002, ..] => false,
            [first, ..] => first & 0xe000 == 0x2000,
        },
    }
}

/// Asks for `path` over `link`: the file, if that is what the answer is and it has at most `most` bytes, and whether the link
/// can be asked again. An error is a link that ended.
fn asked(
    link: &mut BufReader<impl Read + Write>,
    host: &str,
    path: &str,
    most: usize,
) -> io::Result<(Option<Vec<u8>>, bool)> {
    let ask = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: null0z\r\n\r\n");
    link.get_mut().write_all(ask.as_bytes())?;
    link.get_mut().flush()?;
    let mut head = String::new();
    let mut before = link.by_ref().take(HEAD);
    while !head.ends_with("\r\n\r\n") {
        if before.read_line(&mut head)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
    }
    // Any other answer is no file, and one that names another address above all.
    if !head.starts_with("HTTP/1.") || head.get(8..12) != Some(" 200") {
        return Ok((None, false));
    }
    let field = |name: &str| {
        let mut fields = head.lines().filter_map(|line| line.split_once(':'));
        fields.find(|(field, _)| field.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
    };
    let is = |name: &str, what: &str| field(name).is_some_and(|value| value.eq_ignore_ascii_case(what));
    let stays = head.starts_with("HTTP/1.1") && !is("connection", "close");
    if is("transfer-encoding", "chunked") {
        let file = pieces(link, most)?;
        let stays = stays && file.is_some();
        return Ok((file, stays));
    }
    let Some(long) = field("content-length") else {
        let mut file = vec![];
        link.take(most as u64 + 1).read_to_end(&mut file)?;
        return Ok(((file.len() <= most).then_some(file), false));
    };
    let Some(long) = long.parse().ok().filter(|long| *long <= most) else { return Ok((None, false)) };
    let mut file = vec![0; long];
    link.read_exact(&mut file)?;
    Ok((Some(file), stays))
}

/// A file that comes in pieces, each after its size in hex and the last of none.
fn pieces(link: &mut impl BufRead, most: usize) -> io::Result<Option<Vec<u8>>> {
    let mut file = vec![];
    loop {
        let size = said(link)?;
        let size = usize::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16);
        let size = size.map_err(|_| ErrorKind::InvalidData)?;
        if size > most - file.len() {
            return Ok(None);
        }
        let from = file.len();
        file.resize(from + size, 0);
        link.read_exact(&mut file[from..])?;
        // After a piece its line ends; after the last, more fields may stand before the empty line, a few and no more.
        if size > 0 {
            said(link)?.is_empty().then_some(()).ok_or(ErrorKind::InvalidData)?;
            continue;
        }
        for _ in 0..16 {
            if said(link)?.is_empty() {
                return Ok(Some(file));
            }
        }
        return Err(ErrorKind::InvalidData.into());
    }
}

/// The next line, without its end.
fn said(link: &mut impl BufRead) -> io::Result<String> {
    let mut text = String::new();
    link.take(HEAD).read_line(&mut text)?;
    text.strip_suffix("\r\n").map(str::to_owned).ok_or(ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A maker's server that answers as given, whatever it is asked, and for ever if it is to be endless.
    struct Server {
        answers: Vec<u8>,
        at: usize,
        endless: bool,
        heard: Vec<u8>,
    }

    impl Read for Server {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            let mut from = &self.answers[self.at..];
            let read = from.read(into)?;
            self.at += read;
            if read == 0 && self.endless {
                into.fill(b'x');
                return Ok(into.len());
            }
            Ok(read)
        }
    }

    impl Write for Server {
        fn write(&mut self, from: &[u8]) -> io::Result<usize> {
            self.heard.write(from)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn server(answers: &str, endless: bool) -> BufReader<Server> {
        BufReader::new(Server { answers: answers.into(), at: 0, endless, heard: vec![] })
    }

    /// What comes of asking for a file of at most 8 bytes: the file and whether the link stays, or `None` for one that ended.
    fn answered(answer: &str, endless: bool) -> Option<(Option<Vec<u8>>, bool)> {
        asked(&mut server(answer, endless), "files.example", "/boats/05", 8).ok()
    }

    #[test]
    fn a_file_is_asked_for_with_nothing_about_who_asks() {
        let mut link = server(
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nSet-Cookie: who=you\r\n\r\nabcHTTP/1.1 404 No\r\n\r\n",
            false,
        );
        let mut ask = || asked(&mut link, "files.example", "/boats/05", 8).unwrap();
        assert_eq!((ask(), ask()), ((Some(b"abc".to_vec()), true), (None, false)), "two over one link");
        let once = "GET /boats/05 HTTP/1.1\r\nHost: files.example\r\nUser-Agent: null0z\r\n\r\n";
        assert_eq!(
            String::from_utf8(link.into_inner().heard).unwrap(),
            once.repeat(2),
            "and no cookie the second time"
        );
    }

    #[test]
    fn no_more_is_taken_than_a_file_may_have() {
        let ok = "HTTP/1.1 200 OK\r\n";
        let had = |file: &str, stays| Some((Some(file.as_bytes().to_vec()), stays));
        let none = Some((None, false));
        for (answer, endless, comes) in [
            (format!("{ok}Content-Length: 8\r\n\r\n12345678"), false, had("12345678", true)),
            (format!("{ok}Content-Length: 9\r\n\r\n123456789"), false, none.clone()),
            (format!("{ok}Content-Length: 99999999999999999999999\r\n\r\n"), true, none.clone()),
            (format!("{ok}Content-Length: -1\r\n\r\n"), true, none.clone()),
            (format!("{ok}Content-Length: 8\r\n\r\n123"), false, None),
            (format!("{ok}Connection: Close\r\ncontent-length: 2\r\n\r\n12"), false, had("12", false)),
            ("HTTP/1.0 200 OK\r\n\r\n1234".to_owned(), false, had("1234", false)),
            (format!("{ok}\r\n"), true, none.clone()),
            (
                format!("{ok}Transfer-Encoding: chunked\r\n\r\n3;a=b\r\nabc\r\n5\r\ndefgh\r\n0\r\n\r\n"),
                false,
                had("abcdefgh", true),
            ),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\n5\r\nabcde\r\n4\r\n"), true, none.clone()),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n"), true, none.clone()),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\n10000000000000000\r\n"), true, None),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\n"), true, None),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\n0\r\n{}", "a: b\r\n".repeat(99)), true, None),
            (format!("{ok}Transfer-Encoding: chunked\r\n\r\n3\r\nabcdef"), false, None),
            (ok.to_owned(), true, None),
            (format!("{ok}{}", "a: b\r\n".repeat(9_999)), false, None),
            ("HTTP/1.1 302 Found\r\nLocation: https://192.168.0.1/\r\n\r\n".to_owned(), false, none.clone()),
            ("HTTP/1.1 206 Partial\r\nContent-Length: 2\r\n\r\n12".to_owned(), false, none.clone()),
            ("SSH-2.0\r\n\r\n".to_owned(), false, none.clone()),
            (String::new(), false, None),
        ] {
            assert_eq!(answered(&answer, endless), comes, "{}", &answer[..answer.len().min(90)]);
        }
    }

    #[test]
    fn no_place_is_tried_once_the_time_is_over() {
        let site = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = site.local_addr().unwrap();
        assert!(reached(&at, Instant::now() + CONNECT).is_some() && reached(&at, Instant::now()).is_none());
    }

    #[test]
    fn nothing_in_a_home_is_asked() {
        for at in ["1.1.1.1", "100.63.0.1", "100.128.0.1", "172.15.0.1", "172.32.0.1", "192.167.0.1", "2606:4700::1111"]
        {
            assert!(outside(at.parse().unwrap()), "{at}");
        }
        assert!(outside("64:ff9b::101:101".parse().unwrap()), "1.1.1.1 on a network without IPv4");
        for at in [
            "0.0.0.0",
            "10.0.0.1",
            "127.0.0.1",
            "127.9.9.9",
            "100.64.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "192.0.0.1",
            "198.18.0.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "ff02::1",
            "::ffff:192.168.1.1",
            "::192.168.1.1",
            "64:ff9b::c0a8:101",
            "2002:c0a8:101::",
            "2001:0:1::1",
            "2001:db8::1",
        ] {
            assert!(!outside(at.parse().unwrap()), "{at}");
        }
        assert!(Maker::new("https://localhost/").is_none() && Maker::new("http://files.example/").is_none());
    }
}
