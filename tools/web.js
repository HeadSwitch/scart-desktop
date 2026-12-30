// Baut web/index.html (Englisch) und web/de/index.html aus einer Vorlage. Aufruf: node tools/web.js
const fs = require('fs'), path = require('path'), crypto = require('crypto')
const web = path.join(__dirname, '../web'), site = 'https://headswitch.github.io/scart-desktop/', repo = 'https://github.com/HeadSwitch/scart-desktop'
const demo = JSON.parse(fs.readFileSync(path.join(__dirname, '../assets/demo.json')))
const stamp = f => `${f}?v=${crypto.createHash('sha256').update(fs.readFileSync(path.join(web, f))).digest('hex').slice(0, 10)}`
const version = fs.readFileSync(path.join(__dirname, '../Cargo.toml'), 'utf8').match(/^version = "(.*?)"/m)[1].split('.').slice(0, 2).join('.')

function page(de) {
  const t = (en, g) => de ? g : en, up = de ? '../' : '', i = de ? 1 : 0
  const channels = de
    ? [['Kanal Eins', 'Nachrichten', [['Abendnachrichten', 30], ['Der Leuchtturmwärter', 90], ['Spätausgabe', 30], ['Nachtzug', 60]], 1], ['Stadt TV', 'Kultur', [['Rund um die Stadt', 60], ['Küche um acht', 45], ['Hafengeschichten', 75]], 21], ['Natur HD', 'Dokus', [['Unter dem Eis', 90], ['Ein Jahr im Wald', 45], ['Die große Wanderung', 60]], 12], ['Arena', 'Sport', [['Vor dem Anpfiff', 60], ['Spiel des Tages', 120], ['Höhepunkte', 30]], 3], ['Filmklassiker', 'Film', [['Kurzfilme', 40], ['Die stille Stunde', 110], ['Hinter der Kamera', 30]], 4], ['Kinderclub', 'Kinder', [['Mondmaus', 90], ['Gute Nacht, Bär', 30], ['Spieluhr', 60]], 5]]
    : [['Channel One', 'News', [['Evening news', 30], ['The lighthouse keeper', 90], ['Late edition', 30], ['Night train', 60]], 1], ['City TV', 'Culture', [['Around town', 60], ['Kitchen at eight', 45], ['Harbour stories', 75]], 21], ['Nature HD', 'Documentaries', [['Under the ice', 90], ['Forest year', 45], ['The great migration', 60]], 12], ['Arena', 'Sports', [['Warm-up', 60], ['Match of the day', 120], ['Highlights', 30]], 3], ['Classic Film', 'Film', [['Shorts', 40], ['The silent hour', 110], ['Behind the camera', 30]], 4], ['Kids Club', 'Kids', [['Moon mouse', 90], ['Good night, bear', 30], ['Music box', 60]], 5]]
  const data = {
    up, locale: t('en', 'de'), typed: t('moon', 'mond'),
    titles: demo.titles.map(f => ({ key: f.key, name: f.name[i], year: f.year, genre: f.genre[i], minutes: f.minutes, plot: f.plot[i], seasons: f.seasons, art: +f.wide.match(/\d+/)[0], poster: f.poster[i].match(/p-(.*)\.jpg/)[1] })),
    episodes: demo.episodes.map(e => e[i]), arts: demo.episodes.map(e => e[2]),
    channels: channels.map(([name, group, shows, art], n) => ({ key: 'c' + n, name, group, shows, art })),
    sources: [['debrid', 'cloud', 'Debrid'], ['folder', 'folder', t('Videos', 'Videos')]],
    words: {
      home: t('Home', 'Start'), movies: t('Movies', 'Filme'), series: t('Series', 'Serien'), live: t('Live TV', 'Live-TV'), favorites: t('Favorites', 'Favoriten'), sources: t('Your sources', 'Deine Quellen'), all: t('Everything', 'Alles'),
      hours: t('% h % min', '% Std. % Min.'), minutes: t('% min', '% Min.'), left: t('% left', 'Noch %'), part: t('Season %, episode %', 'Staffel %, Folge %'), seasons: t('% seasons', '% Staffeln'), oneSeason: t('1 season', '1 Staffel'), season: t('Season %', 'Staffel %'), episode: t('Episode %', 'Folge %'), code: t('S% E%', 'S% F%'),
      continue: t('Continue watching', 'Weiterschauen'), resume: t('Resume', 'Fortsetzen'), play: t('Play', 'Abspielen'), watch: t('Watch', 'Ansehen'), watched: t('Watched', 'Gesehen'), unwatched: t('Unwatched', 'Ungesehen'), grid: t('Grid', 'Raster'), list: t('List', 'Liste'), close: t('Close details', 'Details schließen'),
      chosen: t('% titles selected', '% Titel ausgewählt'), mark: t('Mark as watched', 'Als gesehen markieren'), unmark: t('Mark as unwatched', 'Als nicht gesehen markieren'), clear: t('Clear selection', 'Auswahl aufheben'), favorite: t('Favorite', 'Favorit'),
      marked: t('% marked as watched', '% als gesehen markiert'), unmarked: t('% marked as unwatched', '% als nicht gesehen markiert'), quoted: t('“%”', '„%“'), titles: t('% titles', '% Titel'), undo: t('Undo', 'Rückgängig'),
      until: t('until %', 'bis %'), from: t('from %', 'ab %'), to: t('to', 'bis'), browse: t('Keep browsing', 'Weiterstöbern'), position: t('Position', 'Stelle'), pause: 'Pause', minus: t('Back 10 seconds', '10 Sekunden zurück'), plus: t('Forward 10 seconds', '10 Sekunden vor'), mute: t('Mute', 'Ton aus'),
      nextChannel: t('Next channel', 'Nächster Sender'), nextEpisode: t('Next episode', 'Nächste Folge'), full: t('Full screen', 'Vollbild'), grow: t('Back to the movie', 'Zurück zum Film'), stop: t('Stop', 'Beenden'),
      typeHint: t('Search: just start typing', 'Suchen: einfach lostippen'), ctrlK: t('Ctrl+K', 'Strg+K'), search: t('Search', 'Suchen'), searchHint: t('Title, genre or year', 'Titel, Genre oder Jahr'), enter: t('Enter to play', 'Enter spielt ab'), nothing: t('Nothing found for “%”', 'Nichts gefunden zu „%“'),
    },
  }
  const title = t('Scart Desktop, a calm free player for Windows and Linux', 'Scart Desktop, der ruhige kostenlose Player für Windows und Linux')
  const about = t('Movies, series and live TV in one window. Plays your folders, your debrid account and Xtream. Free, no ads, no account with us.', 'Filme, Serien und Live-TV in einem Fenster. Spielt deine Ordner, dein Debrid-Konto und Xtream. Kostenlos, ohne Werbung und ohne Konto bei uns.')
  const logo = label => `<svg class="mark" viewBox="0 0 232.5 57" ${label ? `role="img" aria-label="Scart"` : 'aria-hidden="true"'}><g transform="translate(-41.5 -61.5)"><path fill="none" stroke="currentColor" stroke-width="9" d="M76,66h-18a12,12 0,0 0,0 24h6a12,12 0,0 1,0 24h-18M126,66h-10a24,24 0,0 0,0 48h10M196,118.5v-52.5h16a13,13 0,0 1,0 26h-16M238,66h36M256,66v52.5"/><path fill="currentColor" fill-rule="evenodd" d="M137,118.5L155.5,61.5h9L183,118.5h-9.6l-4.2,-13h-18.4l-4.2,13zM153.7,96.5h12.6L160,77.2zM206,94h10.5L233,118.5h-10.5z"/></g></svg>`
  const pins = [[62, 56], [85, 112]].flatMap(([x, y]) => Array.from({ length: 10 }, (_, n) => `<rect x="${x + n * 46}" y="${y}" width="9" height="34" rx="1.5"/>`)).join('')
  const list = (tag, all) => `<dl class="${tag}">${all.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join('')}</dl>`
  // Taste, was sie tut, und wie sie heisst. Auf der gezeichneten Tastatur steht dasselbe.
  const watching = [[' ', t('Pause', 'Pause'), t('Space', 'Leertaste')], ['Escape', t('Browse', 'Stöbern'), 'Esc'], ['f', t('Full screen', 'Vollbild'), 'F'], ['m', t('Mute', 'Ton aus'), 'M'], ['n', t('Next', 'Nächste'), 'N'], ['p', t('Previous', 'Vorige'), 'P'], ['ArrowLeft', '−10 s', '←'], ['ArrowRight', '+10 s', '→'], ['ArrowUp', t('Louder', 'Lauter'), '↑'], ['ArrowDown', t('Quieter', 'Leiser'), '↓'], [',', t('−1 frame', '−1 Bild'), t('Comma', 'Komma')], ['.', t('+1 frame', '+1 Bild'), t('Period', 'Punkt')]]
  const browsing = [['Control', '', t('Ctrl', 'Strg')], ['k', t('Search', 'Suchen'), t('Ctrl+K', 'Strg+K')], ['g', t('Watched', 'Gesehen'), t('Ctrl+G', 'Strg+G')], ['d', t('Favorite', 'Favorit'), t('Ctrl+D', 'Strg+D')], ['a', t('All', 'Alle'), t('Ctrl+A', 'Strg+A')], ['z', t('Undo', 'Zurück'), t('Ctrl+Z', 'Strg+Z')], ['o', t('Open', 'Öffnen'), t('Ctrl+O', 'Strg+O')], ['p', t('On top', 'Vorn'), t('Ctrl+P', 'Strg+P')], ['1', t('Home', 'Start'), t('Ctrl+1', 'Strg+1')], ['2', t('Movies', 'Filme'), t('Ctrl+2', 'Strg+2')], ['3', t('Series', 'Serien'), t('Ctrl+3', 'Strg+3')], ['4', t('Live TV', 'Live-TV'), t('Ctrl+4', 'Strg+4')], ['5', t('Favorites', 'Favoriten'), t('Ctrl+5', 'Strg+5')]]
  const board = de
    ? [['Escape:Esc', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', 'ß', '´', 'Backspace:⌫:2'], ['Tab:Tab:1.5', ...'qwertzuiopü', '+', 'Enter:Enter:1.5'], ['CapsLock:⇪:1.75', ...'asdfghjklöä', '#', '::1.25'], ['Shift:⇧:1.25', '<', ...'yxcvbnm', ',', '.', '-', 'ShiftR:⇧:2.75'], ['Control:Strg:1.5', '::1', 'Alt:Alt:1.25', ' ::6.25', 'AltGraph:AltGr:1.25', '::.75:gap', 'ArrowLeft:←', 'UD', 'ArrowRight:→']]
    : [['Escape:Esc', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=', 'Backspace:⌫:2'], ['Tab:Tab:1.5', ...'qwertyuiop', '[', ']', '\\::1.5'], ['CapsLock:⇪:1.75', ...'asdfghjkl', ';', "'", 'Enter:Enter:2.25'], ['Shift:⇧:2.25', ...'zxcvbnm', ',', '.', '/', 'ShiftR:⇧:2.75'], ['Control:Ctrl:1.5', '::1', 'Alt:Alt:1.25', ' ::6.25', 'AltGraph:Alt:1.25', '::.75:gap', 'ArrowLeft:←', 'UD', 'ArrowRight:→']]
  const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;')
  const cap = (id, label, units, extra = '') => `<b data-k="${esc(id)}" class="u${String(units).replace('.', '-')}${extra}"><i>${esc(label)}</i><s></s></b>`
  const keys = board.map(row => `<div>${row.map(k => {
    if (k === 'UD') return `<span class="ud">${cap('ArrowUp', '↑', 1)}${cap('ArrowDown', '↓', 1)}</span>`
    if (k.length === 1) return cap(k, k.toUpperCase() === k ? k : k === 'ß' ? 'ß' : k.toUpperCase(), 1)
    const [id, label, u = 1, gap] = k.split(':')
    return cap(id, label || (id === '\\' ? '\\' : ''), u, gap ? ' gap' : '')
  }).join('')}</div>`).join('')
  const spoken = (name, all) => `<ul data-layer="${name}">${all.filter(k => k[1]).map(([, what, k]) => `<li><kbd>${k}</kbd> ${what}</li>`).join('')}</ul>`
  const distros = [['Debian, Ubuntu, Mint', 'sudo apt install libmpv2'], ['Fedora', 'sudo dnf install mpv-libs'], ['Arch', 'sudo pacman -S mpv'], ['openSUSE', 'sudo zypper install libmpv2']]
  const place = 'install -Dm755 ~/Downloads/scart ~/.local/bin/scart && ~/.local/bin/scart --install'
  const copy = (id, code) => `<div class="command"><code id="${id}">${esc(code)}</code><button type="button" class="quiet pill small-pill" data-copy="${id}" data-done="${t('Copied', 'Kopiert')}">${t('Copy', 'Kopieren')}</button></div>`

  return `<!doctype html>
<html lang="${t('en', 'de')}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self'; style-src 'self'; script-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'">
<meta name="referrer" content="no-referrer">
<meta name="color-scheme" content="dark">
<title>${title}</title>
<meta name="description" content="${about}">
<link rel="canonical" href="${site}${t('', 'de/')}">
<link rel="alternate" hreflang="en" href="${site}">
<link rel="alternate" hreflang="de" href="${site}de/">
<link rel="alternate" hreflang="x-default" href="${site}">
<meta property="og:type" content="website">
<meta property="og:url" content="${site}${t('', 'de/')}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${about}">
<meta property="og:image" content="${site}img/og.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="${up}icon.svg" type="image/svg+xml">
<link rel="preload" href="${up}fonts/roboto-medium.woff" as="font" type="font/woff" crossorigin>
<link rel="stylesheet" href="${up}${stamp('style.css')}">
<link rel="stylesheet" href="${up}${stamp('window.css')}">
<script type="application/json" id="data">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>
<script src="${up}${stamp('demo.js')}" defer></script>
<script src="${up}${stamp('site.js')}" defer></script>
</head>
<body>
<a class="skip" href="#content">${t('Skip to content', 'Zum Inhalt')}</a>
<header class="bar">
  <a href="#top" aria-label="Scart Desktop" class="brand">${logo()}<span>Desktop</span></a>
  <nav><a href="${t('de/', '../')}" lang="${t('de', 'en')}" hreflang="${t('de', 'en')}">${t('Deutsch', 'English')}</a><a class="pill small-pill" href="#install">${t('Get Scart', 'Scart holen')}</a></nav>
</header>

<main id="content">
<section class="hero" id="top">
  <h1>${t('Movies, series and live TV.<br>Just start typing.', 'Filme, Serien und Live-TV.<br>Tipp einfach los.')}</h1>
  <div><p>${t('Scart is a free player for Windows and Linux. It plays your own folders, your debrid account and Xtream. No ads, no account with us.', 'Scart ist ein kostenloser Player für Windows und Linux. Er spielt deine Ordner, dein Debrid-Konto und Xtream. Ohne Werbung und ohne Konto bei uns.')}</p><a class="pill" href="#install" data-windows="${t('Get it for Windows', 'Für Windows holen')}" data-linux="${t('Get it for Linux', 'Für Linux holen')}">${t('Get Scart', 'Scart holen')}</a></div>
</section>
<div class="desk">
  <div class="win" tabindex="-1" role="group" aria-label="${t('Scart to try out', 'Scart zum Ausprobieren')}"><img src="${up}img/window${t('', '-de')}.webp" width="1320" height="860" alt="${t('Home screen of Scart with a large picture of Metropolis, a list to continue watching and rows of posters', 'Startseite von Scart mit einem großen Bild von Metropolis, einer Liste zum Weiterschauen und Postern')}"></div>
  <div class="try"><p><span class="fine">${t('This window works. Click a poster, double-click to play, or type a title.', 'Das Fenster geht wirklich. Klick auf ein Poster, spiel mit Doppelklick ab oder tipp einen Titel.')}</span><span class="coarse">${t('This window works. Tap a poster, or let it show you around.', 'Das Fenster geht wirklich. Tipp auf ein Poster oder lass dir etwas zeigen.')}</span></p>
    <div><button type="button" data-show="search">${t('Search for something', 'Etwas suchen')}</button><button type="button" data-show="series">${t('Open a series', 'Eine Serie öffnen')}</button><button type="button" data-show="corner">${t('Browse while it plays', 'Stöbern beim Schauen')}</button><button type="button" data-show="live">${t('See what’s on', 'Sehen, was läuft')}</button></div></div>
</div>

<section class="keys" id="keys">
  <div class="top-line"><h2>${t('Your hands stay on the keyboard', 'Die Hände bleiben auf der Tastatur')}</h2>
    <div class="switch" role="group" aria-label="${t('Shortcuts for', 'Tasten für')}"><button type="button" aria-pressed="true" data-layer="watching">${t('While watching', 'Beim Schauen')}</button><button type="button" aria-pressed="false" data-layer="browsing">${t('While browsing', 'Beim Stöbern')}</button></div></div>
  <div class="board" aria-hidden="true" data-watching="${esc(JSON.stringify(watching.map(k => k.slice(0, 2))))}" data-browsing="${esc(JSON.stringify(browsing.map(k => k.slice(0, 2))))}">${keys}</div>
  <div class="spoken">${spoken('watching', watching)}${spoken('browsing', browsing)}</div>
  <p class="small fine">${t('Press a key and it lights up here too. Anything you type goes straight into the search.', 'Drück eine Taste, sie leuchtet auch hier. Was du einfach so tippst, landet in der Suche.')}</p>
</section>

<section class="sources" id="sources">
  <div class="words-top"><h2>${t('Scart comes empty.<br>You plug in what you have.', 'Scart kommt leer.<br>Du steckst an, was du hast.')}</h2><p>${t('As many as you like, all side by side. Scart shows what is yours and doesn’t search anywhere else.', 'So viele du willst, alle nebeneinander. Scart zeigt, was dir gehört, und sucht nirgendwo sonst.')}</p></div>
  <svg class="plug" viewBox="12 12 576 176" role="img" aria-label="${t('Line drawing of a SCART plug with two rows of ten contacts', 'Strichzeichnung eines SCART-Steckers mit zwei Reihen zu je zehn Kontakten')}"><path d="M14,14H536L586,64V186H14Z"/><path d="M34,34H527L566,73V166H34Z"/>${pins}</svg>
  ${list('inputs', [
    [t('Your folders', 'Deine Ordner'), t('Scart knows movies and series by their file names', 'Filme und Serien erkennt Scart am Dateinamen')],
    [t('Debrid account', 'Debrid-Konto'), t('Real-Debrid, AllDebrid, Premiumize and TorBox', 'Real-Debrid, AllDebrid, Premiumize und TorBox')],
    ['Xtream', t('Movies, series and channels from your provider, with a program guide', 'Filme, Serien und Sender von deinem Anbieter, mit Programm')],
    [t('NAS and cloud', 'NAS und Cloud'), t('Anything that speaks WebDAV, like Nextcloud', 'Alles, was WebDAV spricht, zum Beispiel Nextcloud')],
  ])}
</section>

<section class="more">
  <h2>${t('Also in there', 'Auch mit drin')}</h2>
  ${list('lines', [
    [t('Movie in the corner', 'Film in der Ecke'), t('Press Esc and the movie shrinks while you look for the next one', 'Mit Esc schrumpft der Film, und du suchst schon den nächsten aus')],
    [t('Always on top', 'Immer vorn'), t('A small window that stays above your other work', 'Ein kleines Fenster, das über deiner anderen Arbeit bleibt')],
    [t('Several at once', 'Mehrere auf einmal'), t('Hold Ctrl, click a few and mark them all as watched. Undo takes it back', 'Strg halten, ein paar anklicken, alle als gesehen markieren. Rückgängig geht auch')],
    [t('Versions', 'Fassungen'), t('A movie in 4K and 1080p is one title. You pick what plays', 'Ein Film in 4K und 1080p ist ein Titel. Du wählst, was läuft')],
    [t('Catch up', 'Nachholen'), t('Missed a show? Play it from the guide if your provider keeps it', 'Sendung verpasst? Spiel sie aus dem Programm ab, wenn dein Anbieter sie aufhebt')],
    [t('Media keys', 'Medientasten'), t('Pause from your keyboard or your desktop’s media controls', 'Pause per Tastatur oder über die Mediensteuerung deines Desktops')],
    [t('Passwords', 'Passwörter'), t('Kept in your system’s keyring', 'Liegen im Schlüsselbund deines Systems')],
    [t('Privacy', 'Datenschutz'), t('No statistics, no crash reports, no device ID', 'Keine Statistik, keine Absturzberichte, keine Gerätekennung')],
    [t('Updates', 'Updates'), t('Scart tells you when there is a new version. You can turn that off', 'Scart sagt dir, wenn es eine neue Version gibt. Abschalten geht auch')],
    [t('Small', 'Klein'), t('28 MB on Linux, 45 MB on Windows with everything included. Open in a blink', '28 MB unter Linux, 45 MB unter Windows mit allem drin. Im Nu offen')],
  ])}
</section>

<section class="install" id="install">
  <div class="top-line"><h2>${t('On your PC in a minute', 'In einer Minute auf deinem PC')}</h2>
    <div class="switch" role="group" aria-label="${t('Your system', 'Dein System')}" hidden><button type="button" aria-pressed="true" data-system="windows">Windows</button><button type="button" aria-pressed="false" data-system="linux">Linux</button></div></div>
  <div data-for="windows">
    <h3 class="system">Windows</h3>
    <ol>
      <li><h3>${t('Download Scart', 'Scart laden')}</h3><div><p>${t('Everything is included. For Windows 10 and 11, 64-bit.', 'Es ist alles drin. Für Windows 10 und 11 in 64 Bit.')}</p><a class="pill" href="${repo}/releases/latest/download/Scart-Setup.exe">${t('Download for Windows', 'Für Windows herunterladen')}</a></div></li>
      <li><h3>${t('Open it', 'Öffnen')}</h3><div><p>${t('Windows may say it doesn’t know the publisher. That’s because Scart isn’t signed, a certificate costs money every year. If you trust the download, choose <b>More info</b>, then <b>Run anyway</b>.', 'Vielleicht meldet Windows, dass es den Herausgeber nicht kennt. Scart ist nicht signiert, denn ein Zertifikat kostet jedes Jahr Geld. Wenn du dem Download vertraust, wähle <b>Weitere Informationen</b> und dann <b>Trotzdem ausführen</b>.')}</p></div></li>
    </ol>
  </div>
  <div data-for="linux">
    <h3 class="system">Linux</h3>
    <ol>
      <li><h3>${t('Get mpv', 'mpv holen')}</h3><div><p>${t('It plays the videos. Which Linux do you use?', 'Es spielt die Videos ab. Welches Linux hast du?')}</p><div class="switch" role="group" aria-label="Linux">${distros.map(([n, c], k) => `<button type="button" aria-pressed="${!k}" data-command="${esc(c)}">${n}</button>`).join('')}</div>${copy('mpv', distros[0][1])}</div></li>
      <li><h3>${t('Download Scart', 'Scart laden')}</h3><div><p>${t('One single file, nothing to unpack. For 64-bit PCs and distributions from 2020 on, with X11 or Wayland.', 'Eine einzige Datei, nichts zu entpacken. Für 64-Bit-PCs und Distributionen ab 2020, mit X11 oder Wayland.')}</p><a class="pill" href="${repo}/releases/latest/download/scart">${t('Download for Linux', 'Für Linux herunterladen')}</a></div></li>
      <li><h3>${t('Add it to your apps', 'Ins Startmenü legen')}</h3><div><p>${t('This puts Scart in its place. After that you open it like any other app.', 'Das legt Scart an seinen Platz. Danach öffnest du es wie jede andere App.')}</p>${copy('place', place)}</div></li>
    </ol>
  </div>
  <p class="small">${t(`Version ${version} is young. If something is off, <a href="${repo}/issues">tell us</a>. All versions are <a href="${repo}/releases">on GitHub</a>.`, `Version ${version} ist noch jung. Wenn etwas hakt, <a href="${repo}/issues">sag uns Bescheid</a>. Alle Versionen stehen <a href="${repo}/releases">auf GitHub</a>.`)}</p>
</section>
</main>

<footer>
  ${logo(true)}
  <p>${t('Scart is only a player. It doesn’t come with movies, series or channels.', 'Scart ist nur ein Player. Filme, Serien oder Sender bringt es nicht mit.')}</p>
  <p class="links"><a href="https://headswitch.github.io/scart/${t('', 'de/')}">${t('Scart for Fire TV', 'Scart für Fire TV')}</a>
  <a href="${repo}">${t('Source code', 'Quellcode')}</a>
  <a href="${repo}/blob/main/${t('README.md', 'README.de.md')}">${t('Help', 'Hilfe')}</a>
  <a href="${repo}/blob/main/LICENSE">${t('License', 'Lizenz')}</a></p>
  <p class="small">${t('This product uses the TMDB API but is not endorsed or certified by TMDB. The services named here belong to their owners, and Scart is not affiliated with them. This page sets no cookies and counts nobody. It is hosted on GitHub Pages, so GitHub sees your IP address. The window above is a replica for your browser, its movie pictures were drawn for Scart and its channels are made up.', 'Dieses Produkt nutzt die API von TMDB, wird von TMDB aber weder unterstützt noch zertifiziert. Die genannten Dienste gehören ihren Inhabern, Scart hat mit ihnen nichts zu tun. Diese Seite setzt keine Cookies und zählt niemanden. Sie liegt bei GitHub Pages, GitHub sieht also deine IP-Adresse. Das Fenster oben ist ein Nachbau für den Browser, seine Filmbilder sind für Scart gezeichnet und die Sender erfunden.')}</p>
</footer>
</body>
</html>
`
}
fs.mkdirSync(path.join(web, 'de'), { recursive: true })
fs.writeFileSync(path.join(web, 'index.html'), page(false))
fs.writeFileSync(path.join(web, 'de/index.html'), page(true))
