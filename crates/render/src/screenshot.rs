//! F12: the game's picture as it is drawn (without the settings menu or the performance
//! overlay, at the resolution the game is drawn at) saved as a PNG in the player's Pictures
//! folder, in a folder of the game's name. The renderer writes the next game frame it draws
//! (see [`crate::shoot`]); with the game held still (the menu open), the one after it resumes.

use std::path::PathBuf;

/// Asks for a screenshot of the next game frame, and says where it goes.
pub(crate) fn take(title: &str) {
    let Some(pictures) = pictures_folder() else {
        eprintln!("[screenshot] no Pictures folder to save it in");
        return;
    };
    let name = folder_name(title);
    let folder = pictures.join(&name);
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("[screenshot] could not make {}: {e}", folder.display());
        return;
    }
    let (year, month, day, hour, minute, second) = local_time();
    let stamp = format!("{year:04}-{month:02}-{day:02} {hour:02}-{minute:02}-{second:02}");
    // (Two in the same second are numbered.)
    let mut path = folder.join(format!("{name} {stamp}.png"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{name} {stamp} ({n}).png"));
        n += 1;
    }
    eprintln!("[screenshot] {}", path.display());
    crate::shoot(path);
}

/// The game's title as a folder name: what Windows does not allow in one left out.
fn folder_name(title: &str) -> String {
    let name: String = title.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()).collect();
    let name = name.trim().trim_end_matches('.').to_string();
    if name.is_empty() { "Game".into() } else { name }
}

/// Where the player keeps pictures: Windows says (it may have been moved, to OneDrive say);
/// elsewhere `~/Pictures`.
#[cfg(windows)]
fn pictures_folder() -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let mut wide: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: the call writes a string it allocated to `wide`, freed below whatever it says.
    let ok = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_CREATE as u32, std::ptr::null_mut(), &mut wide) } == 0;
    let path = (ok && !wide.is_null()).then(|| {
        // SAFETY: a string the call made, ended by a zero.
        let len = (0..).take_while(|&i| unsafe { *wide.add(i) } != 0).count();
        let units = unsafe { std::slice::from_raw_parts(wide, len) };
        PathBuf::from(String::from_utf16_lossy(units))
    });
    unsafe { CoTaskMemFree(wide as *const core::ffi::c_void) };
    path.or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Pictures")))
}

#[cfg(not(windows))]
fn pictures_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Pictures"))
}

/// The date and time on the player's own clock: year, month, day, hour, minute, second.
#[cfg(windows)]
fn local_time() -> (u32, u32, u32, u32, u32, u32) {
    // SAFETY: the call fills the structure it is given.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    let t: windows_sys::Win32::Foundation::SYSTEMTIME = t;
    (t.wYear.into(), t.wMonth.into(), t.wDay.into(), t.wHour.into(), t.wMinute.into(), t.wSecond.into())
}

/// Elsewhere, UTC (good enough to tell pictures apart and keep them in order).
#[cfg(not(windows))]
fn local_time() -> (u32, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400) as u32);
    // Civil date from a day count, by Howard Hinnant's algorithm.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as u32;
    (year, month, day, rest / 3600, rest % 3600 / 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_make_folder_names() {
        assert_eq!(folder_name("Super Mario Galaxy"), "Super Mario Galaxy");
        assert_eq!(folder_name("A: B?"), "A B");
        assert_eq!(folder_name(" ... "), "Game");
    }
}
