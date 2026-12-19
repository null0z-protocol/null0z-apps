//! "Open without the passphrase on this computer", in a build for the public test network alone: the passphrase
//! kept in the wallet's own folder, so the wallet opens at start without it being typed. While it is kept, the
//! sealing of the words protects nothing on this disk; a main network's build has neither the setting nor the file.

use crate::wallet::Secret;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The file in the wallet's folder.
const FILE: &str = "passphrase";

/// The passphrase kept in `folder`, if the setting is on. A file written by hand may begin with a byte order mark or
/// end a line, which no passphrase typed in the app holds: neither is taken as part of it.
pub fn read(folder: &Path) -> Option<Secret> {
    let file = Secret(fs::read_to_string(folder.join(FILE)).ok()?);
    let kept = file.0.trim_start_matches('\u{feff}').trim_end_matches(['\r', '\n']);
    (!kept.is_empty()).then(|| Secret(kept.to_owned()))
}

/// Whether the setting is on.
pub fn on(folder: &Path) -> bool {
    folder.join(FILE).exists()
}

/// Keeps `passphrase` in `folder`, as the wallet writes its store: a new file synced, then renamed over the old,
/// readable by this user alone where the system says who reads a file. Refused in a folder that cannot be made this
/// user's own.
pub fn keep(folder: &Path, passphrase: &Secret) -> io::Result<()> {
    if !crate::private::own(folder) {
        return Err(io::Error::other("the wallet's folder is open to other accounts on this computer"));
    }
    let new = folder.join("passphrase.new");
    let mut open = fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let mut file = open.open(&new)?;
    file.write_all(passphrase.0.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(new, folder.join(FILE))
}

/// Turns the setting off: the file deleted, and a new one a write cut short left.
pub fn forget(folder: &Path) -> io::Result<()> {
    for file in ["passphrase.new", FILE] {
        match fs::remove_file(folder.join(file)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_passphrase_reads_back_and_is_forgotten() {
        let folder = std::env::temp_dir().join(format!("null0z-remember-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        assert!(read(&folder).is_none() && !on(&folder));
        keep(&folder, &Secret("correct horse".to_owned())).expect("kept");
        assert!(on(&folder) && read(&folder).is_some_and(|kept| kept.0 == "correct horse"));
        assert!(!folder.join("passphrase.new").exists());
        fs::write(folder.join(FILE), "\u{feff}correct horse\r\n").expect("written by hand");
        assert!(read(&folder).is_some_and(|kept| kept.0 == "correct horse"));
        // A write cut short between its sync and its rename leaves the new file: forgetting takes it too.
        fs::write(folder.join("passphrase.new"), "correct horse").expect("written");
        forget(&folder).expect("forgotten");
        assert!(!folder.join("passphrase.new").exists());
        forget(&folder).expect("forgetting twice is no error");
        assert!(read(&folder).is_none() && !on(&folder));
        fs::remove_dir_all(folder).expect("removed");
    }
}
