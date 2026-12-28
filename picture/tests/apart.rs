//! The program as the app starts it: with nothing in its surroundings, in a folder of its own that is empty and stays so,
//! where on Windows no connection can be made.

use nft::Form;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

const BOAT: &[u8] = include_bytes!("rgb.png");

#[test]
fn it_shows_a_picture_with_no_network_and_nothing_in_its_folder() {
    let folder = std::env::temp_dir().join(format!("null0z-picture-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let start = |program: &str| {
        let mut program = Command::new(program);
        program.current_dir(&folder).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        program
    };

    let mut hex = String::new();
    nft::name(BOAT).unwrap().iter().for_each(|byte| write!(hex, "{byte:02x}").unwrap());
    let card = format!(r#"{{"name":"Boat","image":"{hex}"}}"#);
    let form = Form { kind: 0, number: 7, card: nft::name(card.as_bytes()).unwrap(), from: String::new() };
    let mut said = 512_u32.to_le_bytes().to_vec();
    for part in [&form.data(&[]).unwrap()[..], card.as_bytes(), BOAT] {
        said.extend(u32::try_from(part.len()).unwrap().to_le_bytes());
        said.extend(part);
    }
    let mut program = start(env!("CARGO_BIN_EXE_null0z-picture")).spawn().unwrap();
    program.stdin.take().unwrap().write_all(&said).unwrap();
    let is = program.wait_with_output().unwrap();
    assert!(is.status.success() && is.stderr.is_empty(), "{:?}", String::from_utf8_lossy(&is.stderr));
    // It asked for two files, each by a name and a number, and answered with 24 by 16 pixels.
    assert_eq!((is.stdout[0], is.stdout[69]), (b'?', b'?'));
    assert_eq!(is.stdout[138..147], [b'=', 24, 0, 0, 0, 16, 0, 0, 0]);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "it leaves nothing");

    // This program, started the same way, makes no connection: so that one needs none.
    if cfg!(windows) {
        let me = std::env::current_exe().unwrap();
        let mut me = start(me.to_str().unwrap());
        assert!(me.args(["--ignored", "--exact", "no_connection_can_be_made_here"]).status().unwrap().success());
    }
    std::fs::remove_dir(&folder).unwrap();
}

#[test]
#[ignore = "started by the test above, without surroundings"]
fn no_connection_can_be_made_here() {
    assert!(std::net::TcpListener::bind("127.0.0.1:0").is_err() && std::net::UdpSocket::bind("127.0.0.1:0").is_err());
}
