//! Signing in to a site with the wallet, and approving what a site asks (the coin's docs/running.md). A site's
//! link, `nlz:login?` or `nlz:action?`, starts the app, or a second copy that hands it to the one running. The wallet
//! reads who asks and what; the person types the passphrase; the answer goes to that site alone, over HTTPS. Nothing
//! here pays.

use crate::wallet::{Refusal, Secret, Service, Value};
use crate::{App, Message, Screen, cap, icon, labelled, off, pass, style, word};
use iced::widget::{Column, button, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length, Task};
use rpc::Json;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// The longest link taken, in bytes: an action's 23 lines, each byte of them escaped, are under it.
pub const LONGEST: usize = 8_192;
/// The passphrase field's name, by which typing is sent to it.
const FIELD: &str = "site";
/// How long the site has to take the answer, looking its name up included.
const WAIT: Duration = Duration::from_secs(30);

/// The two things a site asks: the start of its link, the wallet's calls that read and answer it, and its screen's
/// title. A login's names no sign-in: a site also links a wallet to an account with one, and its own line says which.
const KINDS: [(&str, [&str; 2], &str); 2] =
    [("nlz:login?", ["login-ask", "login"], "site.login"), ("nlz:action?", ["action-ask", "action"], "site.action")];

/// What a link asks, or `None` for one that asks neither.
fn kind(link: &str) -> Option<([&'static str; 2], &'static str)> {
    KINDS.iter().find(|(start, ..)| link.starts_with(start)).map(|(_, calls, title)| (*calls, *title))
}

/// The link among the program's arguments, if one is a site's.
pub fn link() -> Option<String> {
    std::env::args_os().skip(1).filter_map(|arg| arg.into_string().ok()).find(|arg| kind(arg).is_some())
}

/// What a site asks, as the wallet read it.
#[derive(Clone, Debug)]
pub struct Request {
    /// The site's name in the DNS.
    site: String,
    /// Its own line for a sign-in, or what it asks to be approved, in the wallet's sentences.
    says: Vec<String>,
    /// The address this wallet has there: none at a new site, or for a sign-in while the wallet is locked.
    address: Option<String>,
}

/// A site's request on screen.
#[derive(Debug)]
pub struct Asking {
    link: String,
    request: Option<Request>,
    passphrase: Secret,
    /// Whether the wallet or the site is at work on it.
    busy: bool,
    /// The passphrase just typed did not open the wallet.
    wrong: bool,
    /// Why it came to nothing, once it did.
    end: Option<String>,
}

/// What the person did with a request, or what came of it. An answer carries its link: one for a request no longer on
/// screen is passed over.
#[derive(Clone, Debug)]
pub enum Step {
    /// The wallet has read the link, or refused it.
    Read(String, Result<Request, Refusal>),
    /// The passphrase as typed.
    Typed(Secret),
    /// Yes.
    Yes,
    /// The site's status for the answer, none if it did not reply; or the wallet's refusal to sign.
    Answered(String, Result<Option<u16>, Refusal>),
    /// No, or Close.
    Close,
}

/// Asks the wallet: the service there is, or one started for this question alone.
fn ask(folder: &Path, kept: Option<Arc<Service>>, call: &str, fields: &[(&str, Value)]) -> Result<Json, Refusal> {
    let Some(service) = kept else {
        let service = Service::start(folder, None).map_err(|message| Refusal { code: "service".into(), message })?;
        let said = service.ask(call, fields);
        service.stop();
        return said;
    };
    service.ask(call, fields)
}

/// The request the wallet's answer to `login-ask` or `action-ask` tells.
fn request(ok: &Json) -> Request {
    let text = |key| ok.get(key).text().unwrap_or_default().to_owned();
    let says = match ok.get("says") {
        Json::List(says) => says.iter().filter_map(|said| said.text().map(str::to_owned)).collect(),
        _ => vec![text("text")],
    };
    let site = text("site").trim_start_matches("https://").to_owned();
    Request { site, says, address: ok.get("address").get("short").text().map(str::to_owned) }
}

/// The status in the first line of a site's reply.
fn status(reply: &mut impl Read) -> Option<u16> {
    let mut line = [0; 12];
    reply.read_exact(&mut line).ok()?;
    std::str::from_utf8(&line).ok()?.strip_prefix("HTTP/1.")?.get(2..)?.parse().ok()
}

/// Where the site named `host` is: its place on the internet, port 443. A test's site is where `NULL0Z_SITE` says.
fn place(host: &str) -> Option<TcpStream> {
    #[cfg(test)]
    if let Ok(site) = std::env::var("NULL0Z_SITE") {
        return TcpStream::connect(site).ok();
    }
    (host, 443).to_socket_addrs().ok()?.find_map(|at| TcpStream::connect_timeout(&at, WAIT).ok())
}

/// The authorities whose certificates are taken: Mozilla's list, and in a test the one in `NULL0Z_ROOT`.
fn roots() -> rustls::RootCertStore {
    #[cfg_attr(not(test), expect(unused_mut, reason = "a test adds its own"))]
    let mut roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    #[cfg(test)]
    if let Ok(root) = std::env::var("NULL0Z_ROOT") {
        roots.add(std::fs::read(root).expect("a certificate").into()).expect("an authority");
    }
    roots
}

/// Posts `answer` to `to`, an `https://` address: the status the site replied with. The certificate is checked against
/// the site's name; nothing after the status is read, so no redirect is followed and no cookie kept.
fn post(to: &str, answer: &str) -> Option<u16> {
    let (host, path) = to.strip_prefix("https://")?.split_once('/')?;
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots())
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_owned()).ok()?;
    let mut tls = rustls::ClientConnection::new(Arc::new(config), name).ok()?;
    let mut tcp = place(host)?;
    tcp.set_read_timeout(Some(WAIT)).ok()?;
    tcp.set_write_timeout(Some(WAIT)).ok()?;
    let mut stream = rustls::Stream::new(&mut tls, &mut tcp);
    let size = answer.len();
    let head = format!(
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: null0z\r\nContent-Type: text/plain\r\n\
         Content-Length: {size}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(answer.as_bytes()).ok()?;
    stream.flush().ok()?;
    status(&mut stream)
}

/// [`post`], given up once `WAIT` is over, whatever it then waits for.
fn sent(to: String, answer: String) -> Option<u16> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(post(&to, &answer)));
    told.recv_timeout(WAIT).ok().flatten()
}

/// What is said of a request the wallet refused with `refusal`.
fn why(refusal: Refusal) -> String {
    match refusal.code.as_str() {
        "link" => word("site.link").to_owned(),
        // The wallet program's own end has this code too, and its own words.
        "ended" if refusal.message != word("error.ended") => word("site.ended").to_owned(),
        "transaction" => word("site.transaction").to_owned(),
        "address" => word("site.address.other").to_owned(),
        _ => refusal.message,
    }
}

/// The window put out of the way, so that the site's page or the program that sent the link is in front again.
fn back() -> Task<Message> {
    iced::window::latest().and_then(|window| iced::window::minimize(window, true))
}

impl App {
    /// A site's link came: the wallet is asked what it asks. One request is on screen at a time, so no page can put
    /// another's in its place while the person types; and none comes between them and a payment or a passphrase of the
    /// app's own.
    pub fn linked(&mut self, link: String) -> Task<Message> {
        let Some(([asks, _], _)) = kind(&link) else { return Task::none() };
        if self.site.as_ref().is_some_and(|site| site.end.is_none()) {
            return Task::none();
        }
        // Help read before the wallet is open is no page of its own.
        if let Some(before) = self.before.take() {
            self.screen = before;
        }
        if self.screen != Screen::Locked && !self.opened_now() {
            self.error = Some(word("site.none").to_owned());
            return Task::none();
        }
        let (folder, kept, asked) = (self.folder.clone(), self.service.clone(), link.clone());
        let end = self.at_hand().then(|| word("site.busy").to_owned());
        let (passphrase, busy) = (Secret::default(), end.is_none());
        self.site = Some(Asking { link, request: None, passphrase, busy, wrong: false, end });
        if !busy {
            return Task::none();
        }
        Task::perform(
            off(move || {
                let read = ask(&folder, kept, asks, &[("link", Value::Text(&asked))]).map(|ok| request(&ok));
                (asked, read)
            }),
            |(link, read)| Message::Site(Step::Read(link, read)),
        )
    }

    /// What a step does.
    pub fn site_step(&mut self, step: Step) -> Task<Message> {
        let Some(site) = &mut self.site else { return Task::none() };
        match step {
            Step::Read(link, read) if link == site.link => {
                site.busy = false;
                match read {
                    // Its field is not typed in before the person clicks it: they may be typing the passphrase for
                    // something else as the request comes, and Enter would answer it unread.
                    Ok(request) => site.request = Some(request),
                    Err(refusal) => site.end = Some(why(refusal)),
                }
            }
            Step::Typed(typed) => (site.passphrase, site.wrong) = (typed, false),
            Step::Yes if !site.busy && site.end.is_none() && !site.passphrase.0.is_empty() => return self.site_yes(),
            Step::Answered(link, answered) if link == site.link => {
                site.busy = false;
                site.end = match answered {
                    Err(refusal) if refusal.code == "passphrase" => {
                        site.wrong = true;
                        // They had chosen this field.
                        return iced::widget::operation::focus(FIELD);
                    }
                    Err(refusal) => Some(why(refusal)),
                    Ok(Some(200)) => {
                        self.site = None;
                        return back();
                    }
                    Ok(Some(409)) => Some(word("site.answered").to_owned()),
                    Ok(Some(403)) => Some(word("site.refused").to_owned()),
                    Ok(_) => Some(word("site.silent").to_owned()),
                };
            }
            // Signed and on its way, it is not taken back: how it ends is still said.
            Step::Close if !site.busy || site.request.is_none() => {
                // One never shown leaves the person where they were: what is said of it is about this window.
                if self.site.take().is_some_and(|site| site.request.is_some()) {
                    return back();
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// Yes: the wallet signs under the passphrase, which goes to it for this alone, and the site is sent the answer.
    fn site_yes(&mut self) -> Task<Message> {
        let (folder, kept) = (self.folder.clone(), self.service.clone());
        let Some(site) = &mut self.site else { return Task::none() };
        let Some(([_, answers], _)) = kind(&site.link) else { return Task::none() };
        site.busy = true;
        let (link, passphrase) = (site.link.clone(), std::mem::take(&mut site.passphrase));
        Task::perform(
            off(move || {
                let signed = ask(&folder, kept, answers, &[("link", Value::Text(&link)), pass(&passphrase)]);
                let text = |ok: &Json, key| ok.get(key).text().unwrap_or_default().to_owned();
                let answered = signed.map(|ok| sent(text(&ok, "to"), text(&ok, "answer")));
                (link, answered)
            }),
            |(link, answered)| Message::Site(Step::Answered(link, answered)),
        )
    }

    /// The request's dialog: the site, what it asks, the address, and the passphrase that answers it; then how it
    /// ended.
    pub fn site_asking<'a>(&'a self, site: &'a Asking) -> Element<'a, Message> {
        let title = kind(&site.link).map_or("site.login", |(_, title)| title);
        let close = Message::Site(Step::Close);
        let x = button(icon("x", 18.0, style::now().ink)).style(style::inside).width(40).height(40).padding(10);
        let head = text(word(title)).size(20).font(style::BOLD).color(style::now().head).width(Length::Fill);
        // While the answer is on its way there is nothing to close it with, as `site_step` has it.
        let open = !site.busy || site.request.is_none();
        let page =
            column![row![head].push(open.then(|| x.on_press(close.clone()))).align_y(Alignment::Center)].spacing(20);
        let last = |said: &'static str, message: Message| {
            let button = button(text(word(said)).font(style::BOLD)).style(style::act).padding([14, 24]);
            row![space().width(Length::Fill), button.on_press(message)]
        };
        let page = match (&site.end, &site.request) {
            (Some(said), request) => page
                .push(request.as_ref().map(|request| named(&request.site)))
                .push(text(said.as_str()).color(style::now().warn))
                .push(last("site.close", close)),
            (None, None) => page.push(text(word("site.reading")).color(style::now().muted)),
            (None, Some(request)) => {
                let login = site.link.starts_with(KINDS[0].0);
                let wrong = site.wrong.then(|| text(word("send.passphrase.wrong")).color(style::now().warn));
                let typed = |typed| Message::Site(Step::Typed(typed));
                let field =
                    labelled(word("send.passphrase"), &site.passphrase, typed, Message::Site(Step::Yes), |field| {
                        field.secure(true).id(FIELD)
                    });
                let ready = !site.busy && !site.passphrase.0.is_empty();
                let yes = button(text(word(if site.busy { "site.sending" } else { "site.yes" })).font(style::BOLD))
                    .style(style::act)
                    .padding([14, 24])
                    .on_press_maybe(ready.then_some(Message::Site(Step::Yes)));
                let no = button(text(word("site.no"))).style(style::tall).padding([14, 22]);
                page.push(named(&request.site))
                    .push(self.site_says(request, login))
                    .push(text(word("site.yourself")).font(style::BOLD).color(style::now().head))
                    .push(column![field].push(wrong).spacing(8))
                    .push(
                        row![space().width(Length::Fill)].push(open.then(|| no.on_press(close))).push(yes).spacing(12),
                    )
            }
        };
        container(page).style(style::dialog).padding(28).max_width(544).into()
    }

    /// What the site asks, a line each, and the address it knows this wallet by.
    fn site_says<'a>(&self, request: &'a Request, login: bool) -> Column<'a, Message> {
        let whole = |said: &'a str| text(said).wrapping(text::Wrapping::WordOrGlyph).color(style::now().ink);
        let says = Column::with_children(request.says.iter().map(|said| whole(said).into())).spacing(6);
        let address = match &request.address {
            Some(address) => text(address.as_str()).font(style::MONO).size(14).color(style::now().ink),
            None if self.opened_now() => text(word("site.address.new")).color(style::now().ink),
            None => text(word("site.address.either")).color(style::now().ink),
        };
        column![
            column![cap(if login { "site.says" } else { "site.asks" })]
                .push(container(scrollable(says).width(Length::Fill)).max_height(150))
                .spacing(8),
            column![cap("site.address"), address].spacing(8),
        ]
        .spacing(16)
    }
}

/// The site's name, large and whole.
fn named(site: &str) -> Element<'_, Message> {
    text(site)
        .size(28)
        .font(style::BOLD)
        .wrapping(text::Wrapping::WordOrGlyph)
        .color(style::now().head)
        .width(Length::Fill)
        .into()
}

/// The command that opens a site's link with the program `exe` on `folder`. The folder is always named, before the
/// link, so nothing a link holds can name another.
#[cfg(windows)]
fn command(exe: &Path, folder: &Path) -> String {
    // A path that ends in a backslash would take the quote after it for its own.
    let folder: std::path::PathBuf = folder.components().collect();
    format!("\"{}\" \"{}\" \"%1\"", exe.display(), folder.display())
}

/// Notes for this user alone that links of the kind `scheme` are opened by the command `opens`.
#[cfg(windows)]
fn note(scheme: &str, opens: &str) -> windows_registry::Result<()> {
    let scheme = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\{scheme}"))?;
    scheme.set_string("", "URL:Null0z")?;
    scheme.set_string("URL Protocol", "")?;
    scheme.create(r"shell\open\command")?.set_string("", opens)
}

/// Has Windows open `nlz:` links with this copy of the app, once its wallet program answers them: of several copies, the
/// one last started has them. If Windows will not note it the links stay as they were, and the app works without.
#[cfg(all(windows, not(test)))]
pub fn register(folder: &Path) {
    if let (Ok(exe), Ok(folder)) = (std::env::current_exe(), std::path::absolute(folder)) {
        let _ = note("nlz", &command(&exe, &folder));
    }
}

/// Nothing: a test changes nothing of the computer's, and elsewhere a package says what opens a link.
#[cfg(any(not(windows), test))]
pub const fn register(_: &Path) {}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A request on screen for the picture `name`.
    pub fn drawn(name: &str) -> Asking {
        let action = name.contains("action");
        let says = if action {
            vec![
                "Mend: boat 412 with boat 97, sail.".to_owned(),
                "Costs 20 old rope and 3 tar, kept by the site.".into(),
            ]
        } else {
            vec!["Sign in to Harbour Example".to_owned()]
        };
        let address = (!name.contains("new") && !name.contains("locked")).then(|| "tnlz1qgjf6p...zlum".to_owned());
        let site = if name.contains("long") {
            format!("{}.example", ["harbour"; 9].join("-"))
        } else {
            "play.harbour-boats.example".to_owned()
        };
        Asking {
            link: KINDS[usize::from(action)].0.to_owned(),
            request: Some(Request { site, says, address }),
            passphrase: Secret("a passphrase".to_owned()),
            busy: name.contains("sending"),
            wrong: name.contains("wrong"),
            end: name.ends_with("answered").then(|| word("site.answered").to_owned()),
        }
    }

    /// The app on `screen` with a wallet, and no program run.
    fn app(screen: Screen) -> App {
        let mut app = App::at(std::env::temp_dir().join("null0z-no-such-folder"));
        app.screen = screen;
        app
    }

    fn refusal(code: &str) -> Refusal {
        Refusal { code: code.to_owned(), message: "as the wallet says".to_owned() }
    }

    #[test]
    fn only_a_sites_link_is_one() {
        assert!(kind("nlz:login?site=x").is_some() && kind("nlz:action?site=x").is_some());
        for other in ["nlz:tnlz1q?amount=1", "nlz:loginx?", "NLZ:login?", "C:\\data", "https://nlz:login?", ""] {
            assert!(kind(other).is_none(), "{other}");
        }
    }

    #[test]
    fn a_sites_status_is_read_from_its_first_line_alone() {
        let read = |reply: &str| status(&mut reply.as_bytes());
        assert_eq!(read("HTTP/1.1 200 OK\r\n\r\ntaken"), Some(200));
        assert_eq!(read("HTTP/1.0 409 Conflict\r\n"), Some(409));
        for wrong in ["", "HTTP/1.1 2", "HTTP/2 200 OK\r\n", "<html>200 200 200", "HTTP/1.1 abc"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn an_answer_goes_over_https_alone() {
        assert_eq!(post("http://play.example/x", "a"), None);
        assert_eq!(post("https://play.example", "a"), None);
    }

    #[test]
    fn the_wallets_answers_are_read_whole() {
        let ok = rpc::parse(r#"{"site":"https://play-boats.example","text":"Sign in","address":null}"#).expect("json");
        let read = request(&ok);
        assert_eq!(
            (read.site.as_str(), read.says, read.address),
            ("play-boats.example", vec!["Sign in".to_owned()], None)
        );
        let ok =
            rpc::parse(r#"{"site":"https://a.example","says":["One.","Two."],"address":{"whole":"w","short":"s"}}"#);
        let read = request(&ok.expect("json"));
        assert_eq!((read.says.len(), read.address.as_deref()), (2, Some("s")));
    }

    #[test]
    fn one_request_is_on_screen_at_a_time() {
        let mut app = app(Screen::Locked);
        let _ = app.linked("nlz:login?one".to_owned());
        let _ = app.linked("nlz:login?two".to_owned());
        assert_eq!(app.site.as_ref().map(|site| site.link.as_str()), Some("nlz:login?one"), "the first stays");
        // An answer to another request changes nothing.
        let _ = app.site_step(Step::Answered("nlz:login?two".to_owned(), Ok(Some(200))));
        assert!(app.site.as_ref().is_some_and(|site| site.end.is_none()));
        let _ = app.site_step(Step::Read("nlz:login?one".to_owned(), Err(refusal("link"))));
        // One that has ended makes room for the next.
        let _ = app.linked("nlz:login?two".to_owned());
        assert_eq!(app.site.as_ref().map(|site| site.link.as_str()), Some("nlz:login?two"));
    }

    /// The passphrase typed and Enter pressed as a request arrives, meant for the page beneath, answers nothing: the
    /// request's own field is clicked first.
    #[test]
    fn a_request_takes_no_typing_before_its_field_is_clicked() {
        use iced_test::emulator::{Emulator, Event, Mode};
        use iced_test::{Instruction, Simulator, selector::id};
        let (link, window) = ("nlz:action?one", (1040.0, 720.0));
        let boot = move || {
            let mut app = app(Screen::Locked);
            app.site = Some(Asking { link: link.to_owned(), request: None, busy: true, end: None, ..drawn("action") });
            app.site.as_mut().expect("just set").passphrase = Secret::default();
            (app, Task::none())
        };
        let program = iced::application(boot, App::update, App::view).theme(|_: &App| style::theme());
        let typed = |clicked: bool| {
            let (sender, mut events) = iced_test::futures::futures::channel::mpsc::channel(100);
            let mut emulator = Emulator::new(sender, &program, Mode::Immediate, window.into());
            let request = drawn("action").request.expect("a request");
            emulator.update(&program, Message::Site(Step::Read(link.to_owned(), Ok(request))));
            let mut view = Simulator::with_size(crate::settings(), window, emulator.view(&program));
            let at = view.find(id(FIELD)).expect("the field").bounds().center();
            drop(view);
            let click = format!("click ({}, {})", at.x, at.y);
            // What a step asks for, the keyboard moved among it, is done before the next one.
            let mut rest = |emulator: &mut Emulator<_>| {
                let until = std::time::Instant::now() + Duration::from_millis(300);
                while std::time::Instant::now() < until {
                    match events.try_recv() {
                        Ok(Event::Action(action)) => emulator.perform(&program, action),
                        _ => std::thread::sleep(Duration::from_millis(10)),
                    }
                }
            };
            rest(&mut emulator);
            for step in [click.as_str(), "type \"open\"", "type enter"].into_iter().skip(usize::from(!clicked)) {
                emulator.run(&program, Instruction::parse(step).expect("a step"));
                rest(&mut emulator);
            }
            // Yes empties the field, and the wallet program, which is not there, refuses.
            let site = emulator.into_state().0.site.take().expect("still on screen");
            (site.passphrase.0.len(), site.busy || site.end.is_some())
        };
        assert_eq!(typed(false), (0, false), "typed for something else");
        assert_eq!(typed(true), (0, true), "typed for this");
    }

    #[test]
    fn a_request_does_not_come_between_a_person_and_a_payment_or_a_passphrase() {
        let turned = |screen, set: fn(&mut App)| {
            let mut app = app(screen);
            set(&mut app);
            let _ = app.linked("nlz:login?one".to_owned());
            app.site.take().expect("said").end == Some(word("site.busy").to_owned())
        };
        assert!(turned(Screen::Sending, |_| ()) && turned(Screen::Failed, |_| ()));
        assert!(turned(Screen::Send, |app| app.fields[3] = Secret("typed".to_owned())));
        assert!(turned(Screen::Settings, |app| app.changing.0 = true));
        for screen in [Screen::Locked, Screen::Home, Screen::Send, Screen::Settings] {
            assert!(!turned(screen, |_| ()), "nothing is at hand");
        }
    }

    #[test]
    fn a_link_is_no_sign_of_a_person_and_closes_nothing_unless_it_is_a_sites() {
        let mut app = app(Screen::Home);
        app.touched = std::time::Instant::now().checked_sub(Duration::from_secs(60)).expect("a minute ago");
        let before = app.touched;
        let _ = app.update(Message::Tray(Some(crate::tray::Asked::Link("nlz:login?one".to_owned()))));
        let _ = app.update(Message::Tray(Some(crate::tray::Asked::Open)));
        assert_eq!(app.touched, before);
        (app.site, app.screen, app.before) = (None, Screen::Help, Some(Screen::Locked));
        let _ = app.linked("not a site's".to_owned());
        assert!(app.screen == Screen::Help && app.site.is_none());
    }

    #[test]
    fn a_link_before_there_is_a_wallet_opens_nothing() {
        let mut app = app(Screen::Setup);
        let _ = app.linked("nlz:login?one".to_owned());
        assert!(app.site.is_none() && app.error.as_deref() == Some(word("site.none")));
    }

    #[test]
    fn what_the_site_and_the_wallet_reply_is_said() {
        let link = "nlz:login?one";
        let ends = |answered| {
            let mut app = app(Screen::Locked);
            app.site = Some(Asking { link: link.to_owned(), busy: true, ..drawn("login") });
            let _ = app.site_step(Step::Answered(link.to_owned(), answered));
            let site = app.site.take().expect("still on screen");
            assert!(!site.busy);
            (site.end, site.wrong)
        };
        let said = |name| (Some(word(name).to_owned()), false);
        assert_eq!(ends(Ok(Some(409))), said("site.answered"));
        assert_eq!(ends(Ok(Some(403))), said("site.refused"));
        // A redirect is no yes, and no answer is not a refusal.
        assert_eq!(ends(Ok(Some(302))), said("site.silent"));
        assert_eq!(ends(Ok(None)), said("site.silent"));
        assert_eq!(ends(Err(refusal("ended"))), said("site.ended"));
        assert_eq!(ends(Err(refusal("address"))), said("site.address.other"));
        assert_eq!(ends(Err(refusal("passphrase"))), (None, true), "asked again");
    }

    /// Approved or refused, the window goes behind the page that asked; a request that could not be shown, or that
    /// came to nothing, stays to be read.
    #[test]
    fn an_answered_request_goes_back_to_who_asked() {
        let link = "nlz:login?one";
        let after = |request: bool, busy: bool, step: Step| {
            let mut app = app(Screen::Locked);
            app.site = Some(Asking { link: link.to_owned(), busy, ..drawn("login") });
            app.site.as_mut().expect("just set").request.take_if(|_| !request);
            let back = app.site_step(step).units() > 0;
            (app.site.is_none(), back)
        };
        let answered = |status| Step::Answered(link.to_owned(), Ok(Some(status)));
        assert_eq!(after(true, true, answered(200)), (true, true));
        assert_eq!(after(true, false, Step::Close), (true, true));
        assert_eq!(after(true, true, answered(409)), (false, false));
        assert_eq!(after(true, true, Step::Close), (false, false), "on its way, it is not taken back");
        assert_eq!(after(false, false, Step::Close), (true, false));
    }

    #[test]
    fn locking_closes_a_request_and_what_was_typed_for_it() {
        let mut app = app(Screen::Home);
        app.site = Some(drawn("login"));
        let _ = app.lock();
        assert!(app.site.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn a_link_cannot_name_the_folder() {
        let made = command(Path::new(r"C:\Null0z\null0z.exe"), Path::new(r"C:\Null0z\data\"));
        assert_eq!(made, r#""C:\Null0z\null0z.exe" "C:\Null0z\data" "%1""#);
    }

    #[cfg(windows)]
    #[test]
    fn windows_is_told_what_opens_a_link() {
        let (scheme, user) = (format!("nlz-test-{}", std::process::id()), windows_registry::CURRENT_USER);
        note(&scheme, "one").and_then(|()| note(&scheme, "two")).expect("noted, and again by the next copy");
        let noted = user.open(format!(r"Software\Classes\{scheme}")).expect("the scheme");
        let command = noted.open(r"shell\open\command").and_then(|command| command.get_string(""));
        let marked = noted.get_string("URL Protocol");
        user.remove_tree(format!(r"Software\Classes\{scheme}")).expect("removed");
        assert_eq!((command.expect("the command").as_str(), marked.is_ok()), ("two", true));
    }

    /// The answer's way to a real site: a certificate that is wrong stops it, one that is right does not.
    #[test]
    #[ignore = "reaches sites on the internet"]
    fn a_wrong_certificate_is_refused() {
        for site in ["expired.", "wrong.host.", "self-signed.", "untrusted-root."] {
            assert_eq!(post(&format!("https://{site}badssl.com/"), "a test"), None, "{site}");
        }
        assert!(post("https://badssl.com/", "a test").is_some());
    }
}
