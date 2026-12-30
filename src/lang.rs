//! Englisch und Deutsch. Ohne eigene Wahl gilt die Sprache des Systems: Deutsch auf deutschen Rechnern, sonst Englisch.

use std::sync::atomic::{AtomicBool, Ordering};

// Die Tests pruefen die deutschen Texte.
static GERMAN: AtomicBool = AtomicBool::new(cfg!(test));

pub fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}

/// "de", "en" oder None fuer die Sprache des Systems.
pub fn set(choice: Option<&str>) {
    GERMAN.store(choice.map_or_else(system, |c| c == "de"), Ordering::Relaxed);
}

#[cfg(windows)]
fn system() -> bool {
    crate::windows::german()
}

#[cfg(windows)]
fn locale(_: &str) -> String {
    crate::windows::region().replace('-', "_")
}

#[cfg(not(windows))]
fn system() -> bool {
    locale("LC_MESSAGES").starts_with("de")
}

/// Etwa "de_DE.UTF-8". So wie es auch die C-Bibliothek auswaehlt.
#[cfg(not(windows))]
fn locale(kind: &str) -> String {
    ["LC_ALL", kind, "LANG"].iter().filter_map(|n| std::env::var(n).ok()).find(|v| !v.is_empty()).unwrap_or_default()
}

/// Ob die Uhr hier "8:15 PM" zeigt. Auf Deutsch nie.
pub fn half_day() -> bool {
    !german() && ["en_US", "en_CA", "en_AU", "en_NZ", "en_PH"].iter().any(|l| locale("LC_TIME").starts_with(l))
}

pub fn tr(en: &'static str, de: &'static str) -> &'static str {
    if german() { de } else { en }
}

/// Komma oder Punkt, je nach Sprache.
pub fn number(s: String) -> String {
    if german() { s.replace('.', ",") } else { s }
}

/// Wie format!, aber mit einem Text je Sprache.
#[macro_export]
macro_rules! say {
    ($en:literal, $de:literal $(, $a:expr)* $(,)?) => { if $crate::lang::german() { format!($de $(, $a)*) } else { format!($en $(, $a)*) } };
}
