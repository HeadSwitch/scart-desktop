//! Passwoerter und Schluessel liegen im Schluesselbund des Systems (GNOME Keyring, KWallet, KeePassXC, unter
//! Windows die Anmeldeinformationsverwaltung). Gibt es keinen, kommen sie in eine
//! Datei, die nur der eigene Benutzer lesen darf.

use crate::library::config;
#[cfg(windows)]
use crate::windows as ring;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

#[cfg(not(windows))]
mod ring {
    use secret_service::EncryptionType;
    use secret_service::blocking::SecretService;
    use std::collections::HashMap;

    fn about(id: &str) -> HashMap<&str, &str> {
        HashMap::from([("application", "scart"), ("id", id)])
    }

    fn put(id: &str, secret: &str) -> Result<(), secret_service::Error> {
        let s = SecretService::connect(EncryptionType::Dh)?;
        let c = s.get_default_collection()?;
        if c.is_locked()? { c.unlock()? }
        c.create_item(&format!("Scart: {id}"), about(id), secret.as_bytes(), true, "text/plain")?;
        Ok(())
    }

    pub fn save(id: &str, secret: &str) -> bool {
        put(id, secret).is_ok()
    }

    pub fn load(id: &str) -> Option<String> {
        let s = SecretService::connect(EncryptionType::Dh).ok()?;
        let mut found = s.search_items(about(id)).ok()?;
        let item = found.unlocked.pop().or_else(|| found.locked.pop().filter(|i| i.unlock().is_ok()))?;
        String::from_utf8(item.get_secret().ok()?).ok()
    }

    pub fn forget(id: &str) {
        if let Ok(s) = SecretService::connect(EncryptionType::Dh) && let Ok(found) = s.search_items(about(id)) {
            for i in found.unlocked.iter().chain(&found.locked) { let _ = i.delete(); }
        }
    }
}

fn file() -> PathBuf {
    config().join("zugang.json")
}

fn read_file() -> BTreeMap<String, String> {
    std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_file(all: &BTreeMap<String, String>) -> bool {
    if all.is_empty() {
        let _ = std::fs::remove_file(file());
        return true;
    }
    write_private(&file(), &serde_json::to_string(all).unwrap_or_default())
}

/// Schreibt daneben und tauscht dann. Lesen darf nur der eigene Benutzer.
pub fn write_private(to: &std::path::Path, text: &str) -> bool {
    let _ = to.parent().map(std::fs::create_dir_all);
    let next = to.with_extension("neu");
    let _ = std::fs::remove_file(&next);
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create_new(true);
    // Unter Windows liegt der Ordner im Benutzerprofil, das schon fuer andere gesperrt ist.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how.open(&next).and_then(|mut f| f.write_all(text.as_bytes())).is_ok() && std::fs::rename(next, to).is_ok()
}

/// Gibt zurueck, ob es im Schluesselbund liegt (sonst in der Datei).
pub fn save(id: &str, secret: &str) -> bool {
    let safe = ring::save(id, secret);
    let mut all = read_file();
    if safe { all.remove(id); } else { all.insert(id.into(), secret.into()); }
    write_file(&all);
    safe
}

pub fn load(id: &str) -> Option<String> {
    if let Some(s) = read_file().remove(id) {
        return Some(s);
    }
    ring::load(id)
}

pub fn forget(id: &str) {
    let mut all = read_file();
    if all.remove(id).is_some() { write_file(&all); }
    ring::forget(id);
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn anmeldeinformationen_kommen_zurueck() {
        let id = format!("test-{}", std::process::id());
        assert!(super::save(&id, "ge:h/eim ß"));
        assert_eq!(super::load(&id).as_deref(), Some("ge:h/eim ß"));
        super::forget(&id);
        assert_eq!(super::load(&id), None);
    }
}
