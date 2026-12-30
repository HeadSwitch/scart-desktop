# Scart Desktop

[Webseite](https://headswitch.github.io/scart-desktop/de/) | [English](README.md)

Filme, Serien und Live-TV an einem ruhigen Ort, für Windows und Linux. Die App für Fire TV ist [Scart](https://github.com/HeadSwitch/scart).

![Startseite mit Beispielen und den Folgen einer Serie an der Seite](docs/start.png)

Geschrieben in Rust, gedacht für Maus und Tastatur. Merkt sich, wo man war. Ohne eigene Quelle zeigt die App Beispiele. Für Windows 10
und 11 und für Linux mit X11 und Wayland. Zum Abspielen dient mpv: Unter Windows ist es dabei, unter Linux braucht es `libmpv` (Paket `mpv`,
unter Debian und Ubuntu `libmpv2`).

## Quellen

- **Ordner** auf dem Rechner. Filme und Serien erkennt Scart am Dateinamen.
- **Xtream**: Filme, Serien und Live-TV mit Programm, vergangene Sendungen zum Nachholen, wenn der Anbieter sie aufhebt.
- **TorBox, Real-Debrid, AllDebrid, Premiumize** und jeder andere Speicher mit **WebDAV**. Scart zeigt, was im eigenen Konto liegt, und sucht
  oder prüft dort nichts.
- **Bilder von TMDB** mit eigenem Schlüssel, freiwillig.

Verbindungen gehen nur zu den Quellen, die man selbst einträgt, zu den Bildadressen, die diese nennen, und zu TMDB, falls eingeschaltet.
Außerdem fragt Scart höchstens alle sechs Stunden bei GitHub nach einer neuen Version, GitHub sieht dabei die IP-Adresse. Abschalten geht
unten links unter **Einstellungen**. Von allein wird nichts geladen oder ausgetauscht.
Passwörter liegen im Schlüsselbund des Systems, unter Windows in der Anmeldeinformationsverwaltung. Gibt es keinen, kommen sie in `~/.config/scart/zugang.json`, lesbar nur für den eigenen
Benutzer. Leitet ein Speicher auf einen anderen Rechner um, bekommt der die Zugangsdaten nicht zu sehen.

| Was | Wie |
|---|---|
| Suchen | einfach lostippen oder Strg+K |
| Details | Klick, abspielen mit Doppelklick oder Enter |
| Mehrere wählen | Strg oder Umschalt und Klick, Strg+A |
| Gesehen, Favorit, rückgängig | Strg+G, Strg+D, Strg+Z |
| Bilder größer oder kleiner | Strg und Mausrad |
| Weiterstöbern, der Film läuft klein weiter | Esc |
| Nächste und vorige Folge, nächster und voriger Sender | N und P, Bild hoch und runter |
| Kleines Fenster vor allen anderen | Strg+P (unter Wayland entscheidet der Desktop, ob es vorn bleibt) |

Alle Tasten zeigt F1. Unter Linux legt `scart --install` einen Eintrag im Startmenü an.

Die App spricht Englisch und Deutsch. Sie richtet sich nach dem System, umschalten geht unter **Einstellungen**.

## Bauen

- `cargo run --release` für den eigenen Rechner, `cargo test` für die Tests
- `./build-windows.sh` baut die Installation für Windows unter Linux, `windows/check.ps1` prüft sie bei jeder Version auf einem echten Windows
- `./build.sh` baut in einem alten Debian, damit die Datei auf vielen Distributionen läuft (braucht Docker)

| Datei | Inhalt |
|---|---|
| `library.rs` | Ordner lesen, Dateinamen verstehen (Regeln wie in der App für Fire TV), Verlauf merken |
| `mpv.rs` | Anbindung an libmpv, Bild über OpenGL |
| `cloud.rs`, `xtream.rs`, `tmdb.rs` | Zugriff auf die Quellen und auf TMDB |
| `sources.rs` | Quellen verbinden, einlesen, zwischenspeichern |
| `secret.rs` | Passwörter im Schlüsselbund |
| `app.rs` | Zustand, Tasten, Abspielen |
| `browse.rs`, `channels.rs`, `connect.rs`, `panel.rs`, `palette.rs`, `player.rs` | Oberfläche |
| `update.rs` | Hinweis auf neue Versionen |
| `lang.rs` | Englisch und Deutsch |
| `windows.rs` | Was unter Windows anders geht |
| `system.rs` | Medientasten, Bildschirmschoner, Startmenü |

Einstellungen und Verlauf liegen in `~/.config/scart/stand.json`, Bilder und eingelesene Quellen in `~/.cache/scart`.
Unter Windows liegt beides in `Scart` unter `%APPDATA%` und `%LOCALAPPDATA%`.

## Lizenz

GPL-3.0, siehe [LICENSE](LICENSE). Die Schrift Roboto steht unter der Apache-Lizenz 2.0, unter Linux wird mpv vom System benutzt. Die
Installation für Windows bringt es mit, siehe [NOTICE.txt](windows/NOTICE.txt).
