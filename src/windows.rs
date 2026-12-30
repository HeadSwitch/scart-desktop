//! Was unter Windows anders geht als unter Linux: Anmeldeinformationen, Sprache, Bildschirm und Explorer.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage};
use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};
use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW, SPI_GETWORKAREA, SW_SHOWNORMAL, SystemParametersInfoW};

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

fn target(id: &str) -> Vec<u16> {
    wide(format!("Scart: {id}"))
}

/// Legt ein Passwort in die Anmeldeinformationsverwaltung. Dort liegt es verschluesselt fuer diesen Benutzer.
pub fn save(id: &str, secret: &str) -> bool {
    let (mut name, mut user, mut blob) = (target(id), wide("Scart"), secret.as_bytes().to_vec());
    // SAFETY: Alles, worauf c zeigt, lebt bis nach dem Aufruf. Windows kopiert es.
    unsafe {
        let mut c: CREDENTIALW = std::mem::zeroed();
        c.Type = CRED_TYPE_GENERIC;
        c.TargetName = name.as_mut_ptr();
        c.UserName = user.as_mut_ptr();
        c.CredentialBlob = blob.as_mut_ptr();
        c.CredentialBlobSize = blob.len() as u32;
        c.Persist = CRED_PERSIST_LOCAL_MACHINE;
        CredWriteW(&c, 0) != 0
    }
}

pub fn load(id: &str) -> Option<String> {
    let mut c: *mut CREDENTIALW = null_mut();
    // SAFETY: Bei Erfolg zeigt c auf einen Eintrag von Windows, der bis CredFree gilt.
    unsafe {
        if CredReadW(target(id).as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) == 0 {
            return None;
        }
        let (at, len) = ((*c).CredentialBlob, (*c).CredentialBlobSize as usize);
        let bytes = if at.is_null() { vec![] } else { std::slice::from_raw_parts(at, len).to_vec() };
        CredFree(c as *const _);
        String::from_utf8(bytes).ok()
    }
}

pub fn forget(id: &str) {
    // SAFETY: Der Name lebt bis nach dem Aufruf. Gibt es ihn nicht, passiert nichts.
    unsafe { CredDeleteW(target(id).as_ptr(), CRED_TYPE_GENERIC, 0) };
}

/// Haelt den Bildschirm an, bis es wieder verschwindet. Gilt fuer den Faden, der es angelegt hat.
pub struct Awake;

impl Awake {
    pub fn new() -> Option<Self> {
        // SAFETY: Nur Schalter, keine Zeiger.
        (unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) } != 0).then_some(Awake)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: siehe oben.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

/// Oeffnet eine Seite oder einen Ordner mit dem, was dafuer eingestellt ist.
pub fn open(what: impl AsRef<OsStr>) {
    // SAFETY: Beide Texte leben bis nach dem Aufruf.
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Zeigt eine Datei markiert im Explorer.
pub fn reveal(path: &Path) {
    // Der Explorer liest seine Angaben selbst, die uebliche Art zu zitieren versteht er nicht. In Pfaden sind " verboten.
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// Wo das Fenster beim Start hinkommt: mittig in die Flaeche, die die Taskleiste frei laesst, und nie groesser als sie. Sonst laege auf
/// kleinen Bildschirmen die Steuerung im Player unter der Taskleiste. Gibt Ecke und Groesse in Punkten zurueck.
pub fn place(want: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let mut free = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: Windows schreibt genau ein RECT.
    let (ok, dpi) = unsafe { (SystemParametersInfoW(SPI_GETWORKAREA, 0, &raw mut free as *mut _, 0) != 0, GetDpiForSystem()) };
    if !ok || free.right <= free.left || free.bottom <= free.top {
        return ([0.0; 2], want);
    }
    let scale = dpi.max(96) as f32 / 96.0;
    fit([free.left, free.top, free.right, free.bottom].map(|v| v as f32 / scale), want)
}

fn fit([left, top, right, bottom]: [f32; 4], want: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let size = [want[0].min(right - left), want[1].min(bottom - top)];
    ([left + ((right - left - size[0]) / 2.0).floor(), top + ((bottom - top - size[1]) / 2.0).floor()], size)
}

/// Ein Hinweis des Systems, fuer den Fall, dass Scart selbst nichts zeigen kann.
pub fn tell(text: &str) {
    // SAFETY: Beide Texte leben, bis der Hinweis geschlossen ist.
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Scart").as_ptr(), MB_OK | MB_ICONERROR) };
}

pub fn german() -> bool {
    // SAFETY: Ohne Zeiger. Die unteren zehn Bit nennen die Sprache, 7 ist Deutsch.
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 7 }
}

/// Region fuer Uhrzeit und Datum, zum Beispiel "en-US".
pub fn region() -> String {
    let mut name = [0u16; 85];
    // SAFETY: Die Laenge stimmt mit dem Feld ueberein.
    let n = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn fenster_bleibt_neben_der_taskleiste() {
        // Kleiner Laptop, Leiste unten: volle freie Hoehe, nicht mehr.
        assert_eq!(fit([0.0, 0.0, 1366.0, 720.0], [1320.0, 860.0]), ([23.0, 0.0], [1320.0, 720.0]));
        // Grosser Bildschirm: gewuenschte Groesse, mittig.
        assert_eq!(fit([0.0, 0.0, 1920.0, 1040.0], [1320.0, 860.0]), ([300.0, 90.0], [1320.0, 860.0]));
        // Leiste links.
        assert_eq!(fit([60.0, 0.0, 1024.0, 768.0], [1320.0, 860.0]), ([60.0, 0.0], [964.0, 768.0]));
    }
}
