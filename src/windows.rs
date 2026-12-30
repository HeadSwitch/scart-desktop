//! Was unter Windows anders geht als unter Linux: Anmeldeinformationen, Sprache, Bildschirm und Explorer.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage};
use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};
use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL};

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
