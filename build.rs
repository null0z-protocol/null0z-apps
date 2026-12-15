//! Puts the Null0z mark in the Windows program as its icon, which Explorer, the taskbar and Alt-Tab show: a
//! resource compiled by MinGW's `windres`, the linker the GNU host already uses, so no crate is needed for it.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/null0z.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let icon =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("assets/null0z.ico");
    let script = out.join("icon.rc");
    let object = out.join("icon.o");
    let path = icon.to_string_lossy().replace('\\', "/");
    std::fs::write(&script, format!("1 ICON \"{path}\"\n")).expect("icon.rc written");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".to_owned());
    let made = Command::new(&windres).arg(&script).arg("-O").arg("coff").arg("-o").arg(&object).status();
    assert!(
        made.is_ok_and(|status| status.success()),
        "{windres} (MinGW-w64) is needed to put the icon in the program"
    );
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
