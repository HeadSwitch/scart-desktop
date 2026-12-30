# Scart Desktop

[Website](https://headswitch.github.io/scart-desktop/) | [Deutsch](README.de.md)

Movies, series and live TV in one calm place, for Windows and Linux. Free, no ads, no tracking. The app for Fire TV is
[Scart](https://github.com/HeadSwitch/scart).

![Home screen with examples and the episodes of a series on the side](docs/start.png)

Written in Rust and made for mouse and keyboard. It remembers where you stopped. Without a source of your own it shows examples. For Windows 10
and 11, and for Linux with X11 and Wayland. Playback uses mpv: on Windows it is included, on Linux it needs `libmpv` (package `mpv`, on Debian
and Ubuntu `libmpv2`).

## Sources

- **Folders** on your computer. Scart recognizes movies and series by their file names.
- **Xtream**: movies, series and live TV with a program guide, and past shows to catch up on if your provider keeps them.
- **TorBox, Real-Debrid, AllDebrid, Premiumize** and any other storage with **WebDAV**. Scart shows what is in your own account. It doesn't
  search or check anything there.
- **Pictures from TMDB** with your own key, optional.

Scart only connects to the sources you enter, to the picture addresses they name, and to TMDB if you turn it on. It also asks
GitHub at most every six hours if there is a new version, which tells GitHub your IP address. You can turn that off under **Settings** at the
bottom left. Nothing is downloaded or replaced on its own. Passwords are kept in your
system's keyring. On Windows that is the Credential Manager. If
there is none, they go into `~/.config/scart/zugang.json`, readable only by your user. If a storage redirects to another
machine, that machine never sees your credentials.

| What | How |
|---|---|
| Search | just start typing, or Ctrl+K |
| Details | click, play with a double-click or Enter |
| Select several | Ctrl or Shift and click, Ctrl+A |
| Watched, favorite, undo | Ctrl+G, Ctrl+D, Ctrl+Z |
| Larger or smaller pictures | Ctrl and mouse wheel |
| Keep browsing while the movie continues small | Esc |
| Next and previous episode or channel | N and P, Page Down and Page Up |
| Small window on top of the others | Ctrl+P (on Wayland your desktop decides if it stays on top) |

F1 shows all shortcuts. On Linux, `scart --install` adds Scart to your app menu. The app speaks English and German. It follows your system, and you
can switch under **Settings**.

## Building

- `cargo run --release` for your own machine, `cargo test` for the tests
- `./build-windows.sh` builds the Windows installer on Linux, `windows/check.ps1` tries it on a real Windows during each release
- `./build.sh` builds inside an old Debian so the file runs on many distributions (needs Docker)

| File | Content |
|---|---|
| `library.rs` | Read folders, understand file names, remember progress |
| `cloud.rs`, `xtream.rs`, `tmdb.rs` | Access to the sources and to TMDB |
| `sources.rs` | Connect, read and cache sources |
| `secret.rs` | Passwords in the keyring |
| `mpv.rs` | Playback with libmpv, picture through OpenGL |
| `app.rs` | State, shortcuts, playing |
| `browse.rs`, `channels.rs`, `connect.rs`, `panel.rs`, `palette.rs`, `player.rs` | User interface |
| `update.rs` | Notice about new versions |
| `lang.rs` | English and German |
| `windows.rs` | What works differently on Windows |
| `system.rs` | Media keys, screen saver, app menu |

Settings and history are in `~/.config/scart/stand.json`, pictures and cached sources in `~/.cache/scart`. On
Windows both are in `Scart` under `%APPDATA%` and `%LOCALAPPDATA%`.

## License

GPL-3.0, see [LICENSE](LICENSE). The Roboto font is under the Apache License 2.0. On Linux, mpv is used from your system. The Windows
installer includes it, see [NOTICE.txt](windows/NOTICE.txt).
