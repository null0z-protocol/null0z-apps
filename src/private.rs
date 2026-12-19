//! The program's folder and the wallet's made this user's own before any secret is read or written there. On Windows
//! a folder outside the user's profile, as one unzipped under `C:\` is, takes its drive's permissions, which let every
//! account on the computer change it: another account could read the wallet's files, or replace a program the app
//! starts and run as this user. On Unix the wallet's folder is its owner's alone, as `start` makes it.

use std::path::Path;

/// Makes the folder this program lies in and the wallet's folder `folder` this user's own: whether they are.
pub fn make(folder: &Path) -> bool {
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned()));
    (cfg!(unix) || program.is_some_and(|program| own(&program))) && own(folder)
}

/// Makes `folder` this user's own, made first if it is not there: whether it is. Under the user's profile it is
/// already, and a drive's root is not. Elsewhere it keeps no permission it took from its drive, and this user, the
/// system and the computer's administrators, each named by number, are given the whole of it. Where this user's number
/// cannot be read, the folder is left as it is.
#[cfg(windows)]
pub fn own(folder: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let Some(home) = std::env::var_os("USERPROFILE").and_then(|home| std::fs::canonicalize(home).ok()) else {
        return false;
    };
    let (Ok(()), Ok(at)) = (std::fs::create_dir_all(folder), std::fs::canonicalize(folder)) else { return false };
    if at.starts_with(home) {
        return true;
    }
    // A drive's root, as for a program put straight on a stick, is never taken from the computer's other accounts.
    if at.parent().is_none() {
        return false;
    }
    // The system's own programs, by their place: not ones of the same name beside this program or on the path.
    let Some(system) = std::env::var_os("SystemRoot").map(|root| std::path::PathBuf::from(root).join("System32"))
    else {
        return false;
    };
    // This user by number, as `whoami` says it: a name could be another account's of the same name.
    let mut whoami = std::process::Command::new(system.join("whoami.exe"));
    let Ok(who) = whoami.args(["/user", "/fo", "csv", "/nh"]).creation_flags(0x0800_0000).output() else {
        return false;
    };
    let who = String::from_utf8_lossy(&who.stdout);
    let sid = who.trim().rsplit(',').next().unwrap_or_default().trim_matches('"');
    if !sid.starts_with("S-1-") {
        return false;
    }
    std::process::Command::new(system.join("icacls.exe"))
        .arg(folder)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("*{sid}:(OI)(CI)F"))
        .args(["*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        // No console window opens for it.
        .creation_flags(0x0800_0000)
        .status()
        .is_ok_and(|status| status.success())
}

/// Makes `folder` this user's own, made first if it is not there: whether it is.
#[cfg(unix)]
pub fn own(folder: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(folder).is_ok()
        && std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_under_the_profile_is_already_this_users() {
        let folder = std::env::temp_dir().join(format!("null0z-private-{}", std::process::id()));
        assert!(own(&folder) && folder.is_dir());
        std::fs::remove_dir_all(&folder).expect("the test's own");
    }
}
