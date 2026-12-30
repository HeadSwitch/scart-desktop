// Das Scart-Fenster auf der Seite: ein Nachbau der App, bedienbar mit Maus und Tastatur. Alles hier ist erfunden und laeuft nur im Browser.
const D = JSON.parse(document.getElementById('data').textContent), W = D.words
const win = document.querySelector('.win')
const calm = matchMedia('(prefers-reduced-motion: reduce)')
const ICON = {
  home: 'M4,11L12,4L20,11V20H14.5V14.5H9.5V20H4Z', search: 'M10.5,4.5A6,6 0 1,0 10.5,16.5A6,6 0 1,0 10.5,4.5M15,15L20,20', movies: 'M4,5H20V19H4ZM8,5V19M16,5V19M4,12H8M16,12H20',
  series: 'M3.5,7.5H20.5V19.5H3.5ZM8,3.5L12,7.5L16,3.5', live: 'M12,10.5A1.5,1.5 0 1,0 12,13.5A1.5,1.5 0 1,0 12,10.5M8,16A5.7,5.7 0 0,1 8,8M16,8A5.7,5.7 0 0,1 16,16M5,19A10,10 0 0,1 5,5M19,5A10,10 0 0,1 19,19',
  favorites: 'M12,19.5C5,15 3.5,11.5 3.5,9A4.3,4.3 0 0,1 12,7.5A4.3,4.3 0 0,1 20.5,9C20.5,11.5 19,15 12,19.5Z', folder: 'M3.5,6H10L12,8.5H20.5V19H3.5Z', cloud: 'M7,18.5A4,4 0 0,1 6.8,10.5A5.5,5.5 0 0,1 17.3,9.6A4.5,4.5 0 0,1 17,18.5Z',
  play: '!M7,4.5L19.5,12L7,19.5Z', pause: '!M6.5,5H10V19H6.5ZM14,5H17.5V19H14Z', back: 'M15,5L8,12L15,19', close: 'M6,6L18,18M18,6L6,18', check: 'M5,12.5L10,17.5L19,7', again: 'M5,5V10H10M5.5,10A7,7 0 1,1 5,13.5',
  ahead: 'M19,5V10H14M18.5,10A7,7 0 1,0 19,13.5', volume: 'M4,9.5V14.5H7.5L12,18.5V5.5L7.5,9.5ZM15.5,9A4,4 0 0,1 15.5,15M18,6.5A8,8 0 0,1 18,17.5', mute: 'M4,9.5V14.5H7.5L12,18.5V5.5L7.5,9.5ZM16,9.5L21,14.5M21,9.5L16,14.5',
  next: '!M5,5L15,12L5,19ZM16.5,5H19V19H16.5Z', full: 'M4,9V4H9M15,4H20V9M20,15V20H15M9,20H4V15', grid: 'M4,4H10V10H4ZM14,4H20V10H14ZM4,14H10V20H4ZM14,14H20V20H14Z', list: 'M4,6H20M4,12H20M4,18H20',
}
const h = s => String(s).replace(/[&<>"]/g, c => '&#' + c.charCodeAt() + ';')
const icon = n => `<svg viewBox="0 0 24 24" class="${ICON[n][0] === '!' ? 'solid' : ''}" aria-hidden="true"><path d="${ICON[n].replace('!', '')}"/></svg>`
const $ = q => win.querySelector(q), $$ = q => [...win.querySelectorAll(q)]
const T = Object.fromEntries(D.titles.map(t => [t.key, t]))
const wide = t => `${D.up}img/b-${t.art}.webp`, poster = t => `${D.up}img/p-${t.poster}.webp`

const S = { place: 'home', chosen: [], panel: false, season: 1, list: false, unseen: false, seen: new Set(['m5', 's1-1-1', 's1-1-2']), fav: new Set(['m6', 's2']), left: { m1: .35, 's1-1-3': .62, m2: .23, m8: .51 }, order: ['m1', 's1', 'm2', 'm8'], now: null, corner: false, found: null, pick: 0, undo: null, muted: false }
const key = (t, s, n) => t.seasons ? `${t.key}-${s}-${n}` : t.key
const current = t => {
  for (let s = 1; s <= t.seasons; s++) for (let n = 1; n <= D.episodes.length; n++) if (S.left[key(t, s, n)]) return [s, n]
  for (let s = 1; s <= t.seasons; s++) for (let n = 1; n <= D.episodes.length; n++) if (!S.seen.has(key(t, s, n))) return [s, n]
  return [1, 1]
}
const mine = t => t.seasons ? key(t, ...current(t)) : t.key
const done = t => t.seasons ? Array.from({ length: t.seasons * D.episodes.length }, (_, i) => key(t, 1 + Math.floor(i / D.episodes.length), 1 + i % D.episodes.length)).every(k => S.seen.has(k)) : S.seen.has(t.key)
const time = m => m >= 60 ? W.hours.replace('%', Math.floor(m / 60)).replace('%', m % 60) : W.minutes.replace('%', m)
const note = t => t.seasons ? W.part.replace('%', current(t)[0]).replace('%', current(t)[1]) : S.left[t.key] ? W.left.replace('%', time(Math.round(t.minutes * (1 - S.left[t.key])))) : t.year
const bar = f => f ? `<u><i data-f="${f}"></i></u>` : ''
// Stile im HTML verbietet die Seite sich selbst, deshalb kommen Laengen erst danach.
const fill = root => root.querySelectorAll('[data-f]').forEach(e => { e.style.width = e.dataset.f * 100 + '%' })
const round = (act, ic, label, on) => `<button type="button" class="round${on ? ' on' : ''}" data-do="${act}" aria-label="${h(label)}" title="${h(label)}">${icon(ic)}</button>`

const LOGO = '<svg class="plate" viewBox="-3 -3 246 106" aria-hidden="true"><path d="M2,2H204L238,36V98H2Z"/><g transform="translate(15.6 -9.4) scale(.66)"><path stroke-width="10" d="M76,66h-18a12,12 0,0 0,0 24h6a12,12 0,0 1,0 24h-18M126,66h-10a24,24 0,0 0,0 48h10M196,118.5v-52.5h16a13,13 0,0 1,0 26h-16M238,66h36M256,66v52.5"/><path stroke="none" fill="currentColor" fill-rule="evenodd" d="M137,118.5L155.5,61.5h9L183,118.5h-9.6l-4.2,-13h-18.4l-4.2,13zM153.7,96.5h12.6L160,77.2zM206,94h10.5L233,118.5h-10.5z"/></g></svg>'
function side() {
  const row = (p, ic, name) => `<button type="button" data-place="${p}" class="${S.place === p ? 'on' : ''}" ${S.place === p ? 'aria-current="true"' : ''} title="${h(name)}">${icon(ic)}<span>${h(name)}</span></button>`
  $('.side').innerHTML = LOGO + ['home', 'movies', 'series', 'live', 'favorites'].map(p => row(p, p, W[p])).join('') + `<b>${h(W.sources)}</b>` + D.sources.map(([p, ic, name]) => row(p, ic, name)).join('')
}
const titles = () => D.titles.filter(t => ({ movies: !t.seasons, series: t.seasons, favorites: S.fav.has(t.key), debrid: ['m7', 'm9', 'm10', 'm11', 's3'].includes(t.key), folder: ['m3', 'm5', 'm6', 's2'].includes(t.key) })[S.place] ?? true).filter(t => !S.unseen || !done(t))

function tile(t) {
  return `<button type="button" class="tile${S.chosen.includes(t.key) ? ' on' : ''}" data-key="${t.key}" aria-label="${h(t.name)}"><span class="pic"><img src="${poster(t)}" alt="" width="240" height="360" loading="lazy">${done(t) ? `<em>${icon('check')}</em>` : ''}${bar(S.left[mine(t)])}<b class="dot" data-do="play">${icon('play')}</b></span><strong>${h(t.name)}</strong><small>${h(note(t))}</small></button>`
}
function rowOf(t) {
  return `<button type="button" class="row${S.chosen.includes(t.key) ? ' on' : ''}" data-key="${t.key}"><img src="${wide(t)}" alt="" width="64" height="36" loading="lazy"><strong>${h(t.name)}</strong><span>${h(t.genre)}</span><span>${t.year}</span><span>${t.seasons ? W.seasons.replace('%', t.seasons) : time(t.minutes)}</span><span>${done(t) ? h(W.watched) : bar(S.left[mine(t)])}</span></button>`
}
function start() {
  const all = S.order.map(k => T[k]).filter(t => S.left[mine(t)])
  if (!all.length) return ''
  const [t, ...rest] = all
  return `<div class="lead"><button type="button" class="big" data-key="${t.key}" aria-label="${h(t.name)}"><img src="${wide(t)}" alt="" width="1280" height="720"></button><div class="on-it"><strong>${h(t.name)}</strong><div><button type="button" class="go" data-key="${t.key}" data-do="play">${icon('play')}${h(W.resume)}</button><span>${h(note(t))}</span>${bar(S.left[mine(t)])}</div></div>
    <div class="going"><h4>${h(W.continue)}</h4>${rest.slice(0, 3).map(t => `<button type="button" data-key="${t.key}"><span class="pic"><img src="${wide(t)}" alt="" width="99" height="56"><b class="dot" data-do="play">${icon('play')}</b></span><span><strong>${h(t.name)}</strong><small>${h(note(t))}</small>${bar(S.left[mine(t)])}</span></button>`).join('')}</div></div>`
}
const clock = new Intl.DateTimeFormat(D.locale, { hour: 'numeric', minute: '2-digit' })
/** Was auf einem erfundenen Sender gerade laeuft: Beginn und Ende richten sich nach der echten Uhr. */
function shows(c, count = 9) {
  const out = [], now = Date.now()
  let at = now - (now % 18e5) - 18e5 * 4, i = 0
  while (out.length < count + 4) { const [name, m] = c.shows[i++ % c.shows.length]; out.push({ name, from: at, to: at + m * 6e4 }); at += m * 6e4 }
  return out.filter(s => s.to > now - 54e5).slice(0, count)
}
const onAir = c => { const l = shows(c), i = l.findIndex(s => s.to > Date.now()); return [l[i], l[i + 1]] }
const share = s => Math.min(1, Math.max(.02, (Date.now() - s.from) / (s.to - s.from)))
function live() {
  return D.channels.map(c => { const [a, b] = onAir(c); return `<button type="button" class="channel${S.chosen.includes(c.key) ? ' on' : ''}" data-key="${c.key}"><span class="pic"><img src="${D.up}img/b-${c.art}.webp" alt="" width="71" height="40" loading="lazy"><b class="dot" data-do="play">${icon('play')}</b></span><strong>${h(c.name)}</strong><span>${h(a.name)}<small>${h(W.until.replace('%', clock.format(a.to)))}</small><u><i data-f="${share(a)}"></i></u></span><span class="then">${h(b.name)}<small>${h(W.from.replace('%', clock.format(b.from)))}</small></span></button>` }).join('')
}
function body() {
  const list = S.place === 'live' ? D.channels : titles(), name = W[S.place] ?? D.sources.find(s => s[0] === S.place)[2]
  const tools = S.place === 'live' ? '' : `<button type="button" class="chip${S.unseen ? ' on' : ''}" data-do="unseen" aria-pressed="${S.unseen}">${h(W.unwatched)}</button>${round('grid', 'grid', W.grid, !S.list)}${round('list', 'list', W.list, S.list)}`
  $('.body').innerHTML = (S.place === 'home' ? start() : '') + `<div class="tools"><h3>${h(S.place === 'home' ? W.all : name)}</h3><span>${list.length}</span>${tools}</div>` +
    (S.place === 'live' ? `<div class="channels">${live()}</div>` : S.list ? `<div class="rows">${list.map(rowOf).join('')}</div>` : `<div class="grid">${list.map(tile).join('')}</div>`)
  fill($('.body'))
}
function panel() {
  const p = $('.panel'), open = S.panel && S.chosen.length
  win.classList.toggle('with', !!open)
  p.inert = !open
  if (!open) return
  const close = round('close', 'close', W.close, true)
  if (S.chosen.length > 1) {
    const ts = S.chosen.map(k => T[k]).filter(Boolean), all = ts.every(done)
    p.innerHTML = `${close}<div class="several"><div class="stack">${ts.slice(-3).map(t => `<img src="${poster(t)}" alt="" width="118" height="177">`).join('')}</div><h3>${h(W.chosen.replace('%', ts.length))}</h3><button type="button" class="go" data-do="seen">${icon('check')}${h(all ? W.unmark : W.mark)}</button><button type="button" class="go quiet" data-do="none">${icon('close')}${h(W.clear)}</button></div>`
    return
  }
  const c = D.channels.find(c => c.key === S.chosen[0])
  if (c) {
    p.innerHTML = `${close}<div class="head"><img class="logo" src="${D.up}img/b-${c.art}.webp" alt="" width="96" height="54"><h3>${h(c.name)}</h3><p class="dim">${h(c.group)}</p><button type="button" class="go" data-do="play">${icon('play')}${h(W.watch)}</button></div><div class="guide">${shows(c, 12).map(s => { const on = s.from <= Date.now() && s.to > Date.now(); return `<div class="${on ? 'on' : s.to < Date.now() ? 'past' : ''}"><span>${h(s.name)}${on ? `<u><i data-f="${share(s)}"></i></u>` : ''}</span><small>${clock.format(s.from)}</small></div>` }).join('')}</div>`
    return fill(p)
  }
  const t = T[S.chosen[0]], k = mine(t), going = S.left[k], [s, n] = t.seasons ? current(t) : []
  const eps = !t.seasons ? '' : (t.seasons > 1 ? `<div class="tabs">${Array.from({ length: t.seasons }, (_, i) => `<button type="button" class="${S.season === i + 1 ? 'on' : ''}" data-season="${i + 1}">${h(W.season.replace('%', i + 1))}</button>`).join('')}</div>` : '') +
    `<div class="eps">${D.episodes.map((e, i) => { const k = key(t, S.season, i + 1); return `<button type="button" data-episode="${i + 1}" class="${S.seen.has(k) ? 'seen' : ''}"><i>${i + 1}</i>${icon('play')}<span>${h(S.season === 1 ? e : W.episode.replace('%', i + 1))}${bar(S.left[k])}</span>${S.seen.has(k) ? icon('check') : ''}</button>` }).join('')}</div>`
  p.innerHTML = `${close}<img class="top" src="${wide(t)}" alt="" width="348" height="196"><div class="head"><h3>${h(t.name)}</h3><p class="dim">${[t.year, t.seasons ? (t.seasons > 1 ? W.seasons.replace('%', t.seasons) : W.oneSeason) : time(t.minutes), t.genre].map(h).join(', &nbsp;')}</p>
    <div class="acts"><button type="button" class="go" data-do="play">${icon('play')}${h(going ? W.resume : W.play)}${t.seasons ? ` ${W.code.replace('%', s).replace('%', n)}` : ''}</button>${round('fav', 'favorites', W.favorite, S.fav.has(t.key))}${round('seen', 'check', done(t) ? W.unmark : W.mark, done(t))}</div>${bar(going)}<p>${h(t.plot)}</p>${eps}</div>`
  fill(p)
}
const draw = () => { side(); body(); panel() }

let wait
function choose(k, e = {}) {
  if ((e.ctrlKey || e.metaKey) && T[k]) S.chosen = S.chosen.includes(k) ? S.chosen.filter(o => o !== k) : [...S.chosen.filter(o => T[o]), k]
  else { S.chosen = [k]; if (T[k]?.seasons) S.season = current(T[k])[0] }
  $$('.body [data-key]').forEach(b => b.classList.toggle('on', S.chosen.includes(b.dataset.key)))
  // Wie in der App: erst abwarten, ob ein zweiter Klick kommt, sonst rutscht das Raster unter der Maus weg.
  clearTimeout(wait)
  wait = setTimeout(() => { S.panel = S.chosen.length > 0; panel() }, S.panel ? 0 : 260)
}
function go(place) { S.place = place; S.chosen = []; S.panel = false; S.unseen = false; draw(); $('.body').scrollTop = 0 }

// ---- Abspielen
let beat
const film = () => S.now && ($('.film'))
function play(k, s, n) {
  clearTimeout(wait)
  save()
  const c = D.channels.find(c => c.key === k), t = T[k]
  if (c) S.now = { key: k, name: c.name, sub: W.live, art: c.art, live: c, at: 0, long: 0 }
  else {
    if (t.seasons && !s) [s, n] = current(t)
    const id = key(t, s, n), long = (t.seasons ? 40 : t.minutes) * 60
    S.now = { key: k, id, s, n, name: t.name, sub: t.seasons ? `${W.part.replace('%', s).replace('%', n)}${s === 1 ? ': ' + D.episodes[n - 1] : ''}` : String(t.year), art: t.seasons ? D.arts[n - 1] : t.art, at: (S.left[id] ?? 0) * long, long }
    S.seen.delete(id)
    S.order = [k, ...S.order.filter(o => o !== k)]
  }
  S.corner = false; S.found = null; search()
  const f = $('.film')
  f.innerHTML = `<div class="shot"><img src="${D.up}img/b-${S.now.art}.webp" alt=""></div><div class="over"><div class="head">${round('corner', 'back', W.browse)}<span><strong>${h(S.now.name)}</strong><small>${h(S.now.sub)}</small></span></div>
    <div class="feet">${c ? `<div class="air"></div>` : ''}<input type="range" min="0" max="1000" value="0" aria-label="${h(W.position)}" ${c ? 'disabled' : ''}><div>${round('pause', 'pause', W.pause)}${c ? '' : round('minus', 'again', W.minus) + round('plus', 'ahead', W.plus)}${round('mute', S.muted ? 'mute' : 'volume', W.mute)}<time></time><i></i>${c || t.seasons ? round('next', 'next', c ? W.nextChannel : W.nextEpisode) : ''}${round('full', 'full', W.full)}</div></div></div><button type="button" class="grow" data-do="grow" aria-label="${h(W.grow)}"></button>${round('stop', 'close', W.stop)}`
  f.hidden = false
  clearInterval(beat)
  beat = setInterval(() => { if (!S.now.paused && !S.now.live) S.now.at = Math.min(S.now.long, S.now.at + 1); tick() }, 1000)
  view(); tick(); wake()
  // Sonst gehoeren Leertaste und Pfeile gleich wieder der Seite.
  win.focus({ preventScroll: true })
}
const stamp = s => (s >= 3600 ? Math.floor(s / 3600) + ':' : '') + String(Math.floor(s / 60 % 60)).padStart(s >= 3600 ? 2 : 1, 0) + ':' + String(Math.floor(s % 60)).padStart(2, 0)
function tick() {
  if (!S.now) return
  const f = $('.film'), r = f.querySelector('input')
  if (S.now.live) {
    const [a, b] = onAir(S.now.live)
    r.value = share(a) * 1000
    f.querySelector('.air').innerHTML = `<span><strong>${clock.format(a.from)} ${h(W.to)} ${clock.format(a.to)}</strong> ${h(a.name)}</span><span>${h(W.from.replace('%', clock.format(b.from)))} ${h(b.name)}</span>`
  } else { r.value = S.now.at / S.now.long * 1000; f.querySelector('time').textContent = `${stamp(S.now.at)} / ${stamp(S.now.long)}` }
  r.style.setProperty('--done', r.value / 10 + '%')
}
function view() {
  const f = $('.film')
  f.classList.toggle('small', S.corner); f.classList.toggle('still', !!S.now?.paused)
  f.querySelector('.over').inert = S.corner
  f.querySelector('.grow').hidden = !S.corner
  $('.ui').inert = !!S.now && !S.corner
}
let sleep
function wake() { const f = $('.film'); f.classList.add('awake'); clearTimeout(sleep); sleep = setTimeout(() => S.now?.paused || f.classList.remove('awake'), 2600) }
function pause() { S.now.paused = !S.now.paused; const b = $('.film [data-do=pause]'); b.innerHTML = icon(S.now.paused ? 'play' : 'pause'); view(); wake() }
function save() {
  if (!S.now?.id) return
  const f = S.now.at / S.now.long
  if (f > .97) { delete S.left[S.now.id]; S.seen.add(S.now.id) } else if (S.now.at > 5) S.left[S.now.id] = f
}
function corner() { save(); S.corner = true; view(); draw(); $('.film .grow').focus({ preventScroll: true }) }
function stop() { save(); clearInterval(beat); S.now = null; $('.film').hidden = true; $('.film').innerHTML = ''; $('.ui').inert = false; draw(); win.focus({ preventScroll: true }) }
function next(by = 1) {
  const n = S.now
  if (n.live) { const i = D.channels.indexOf(n.live); return play(D.channels[(i + by + D.channels.length) % D.channels.length].key) }
  if (n.n && D.episodes[n.n - 1 + by]) play(n.key, n.s, n.n + by)
}
function skip(by) { if (!S.now.live) { S.now.at = Math.min(S.now.long, Math.max(0, S.now.at + by)); tick(); wake() } }

// ---- Schnellsuche
const plain = s => s.toLowerCase().normalize('NFD').replace(/\p{Mn}/gu, '')
function hits(q) {
  if (!q.trim()) return S.order.map(k => T[k]).slice(0, 4)
  const w = plain(q.trim()), rank = t => { const n = plain(t.name); return n.startsWith(w) ? 0 : n.split(' ').some(p => p.startsWith(w)) ? 1 : n.includes(w) ? 2 : plain(t.genre).startsWith(w) || String(t.year) === w ? 3 : 9 }
  return D.titles.filter(t => rank(t) < 9).sort((a, b) => rank(a) - rank(b)).slice(0, 6)
}
function open(q = '') {
  if (S.now && !S.corner) corner()
  S.found = q; S.pick = 0; search()
  const i = $('.find input'); i.value = q; i.focus({ preventScroll: true })
}
function search() {
  const f = $('.find'), on = S.found !== null
  f.hidden = !on
  if (!on) return
  const all = hits(S.found)
  S.pick = Math.min(S.pick, Math.max(0, all.length - 1))
  $('.hits').innerHTML = all.length ? all.map((t, i) => `<button type="button" data-hit="${t.key}" class="${i === S.pick ? 'on' : ''}" tabindex="-1"><img src="${wide(t)}" alt="" width="75" height="42"><span><strong>${h(t.name)}</strong><small>${h(note(t))}</small></span><kbd>${h(W.enter)}</kbd></button>`).join('') : `<p>${h(W.nothing.replace('%', S.found.trim()))}</p>`
}

let gone
function toast(text, undo) {
  const t = $('.toast')
  t.innerHTML = `<span>${h(text)}</span>${undo ? `<button type="button" data-do="undo">${h(W.undo)}</button>` : ''}`
  S.undo = undo; t.classList.add('on'); clearTimeout(gone); gone = setTimeout(() => { t.classList.remove('on'); S.undo = null }, 6000)
}
function seen() {
  const ts = S.chosen.map(k => T[k]).filter(Boolean), on = !ts.every(done), old = [new Set(S.seen), { ...S.left }]
  for (const t of ts) for (const k of t.seasons ? Array.from({ length: t.seasons * D.episodes.length }, (_, i) => key(t, 1 + Math.floor(i / D.episodes.length), 1 + i % D.episodes.length)) : [t.key]) { delete S.left[k]; on ? S.seen.add(k) : S.seen.delete(k) }
  draw()
  toast((on ? W.marked : W.unmarked).replace('%', ts.length === 1 ? W.quoted.replace('%', ts[0].name) : W.titles.replace('%', ts.length)), () => { [S.seen, S.left] = old; draw() })
}
const act = {
  play: e => play(e.closest('[data-key]')?.dataset.key ?? S.chosen[0]), unseen: () => { S.unseen = !S.unseen; body() }, grid: () => { S.list = false; body() }, list: () => { S.list = true; body() }, close: () => { S.panel = false; S.chosen = []; draw() }, none: () => act.close(),
  fav: () => { const k = S.chosen[0]; S.fav.has(k) ? S.fav.delete(k) : S.fav.add(k); panel(); if (S.place === 'favorites') body() }, seen, undo: () => { S.undo?.(); $('.toast').classList.remove('on') }, find: () => open(),
  corner, pause, minus: () => skip(-10), plus: () => skip(10), next: () => next(), stop, grow: () => { S.corner = false; view(); wake() },
  mute: () => { S.muted = !S.muted; $('.film [data-do=mute]').innerHTML = icon(S.muted ? 'mute' : 'volume') }, full: () => document.fullscreenElement ? document.exitFullscreen() : win.requestFullscreen?.(),
}
win.addEventListener('click', e => {
  win.classList.add('used')
  const b = e.target.closest('button, .dot'), d = b?.dataset
  if (e.target.matches('.find')) { S.found = null; return search() }
  if (!b) { if (e.target.closest('.shot')) pause(); return }
  if (d.do) return act[d.do](b)
  if (d.place) return go(d.place)
  if (d.hit) return play(d.hit)
  if (d.season) { S.season = +d.season; return panel() }
  if (d.episode) return play(S.chosen[0], S.season, +d.episode)
  if (d.key) e.detail === 2 ? play(d.key) : choose(d.key, e)
})
win.addEventListener('pointermove', () => S.now && !S.corner && wake())
win.addEventListener('input', e => {
  if (e.target.matches('.find input')) { S.found = e.target.value; S.pick = 0; search() }
  if (e.target.matches('.film input')) { S.now.at = e.target.value / 1000 * S.now.long; tick(); wake() }
})

// Getippt wird fuers Fenster, solange es zu sehen ist.
let near = false
new IntersectionObserver(l => { near = l.at(-1).intersectionRatio > .4 }, { threshold: [0, .4, .5] }).observe(win)
addEventListener('keydown', e => {
  const inside = win.contains(document.activeElement), big = S.now && !S.corner
  if (S.found !== null) {
    const all = hits(S.found)
    if (e.key === 'Escape') { S.found = null; search(); win.focus({ preventScroll: true }) }
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { S.pick = (S.pick + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % (all.length || 1); search() }
    else if (e.key === 'Enter' && all[S.pick]) play(all[S.pick].key)
    else return
    return e.preventDefault()
  }
  if (!near || e.altKey) return
  const k = e.key.toLowerCase()
  if (e.ctrlKey || e.metaKey) {
    const run = { k: () => open(), g: () => inside && S.chosen.length && seen(), z: () => S.undo && act.undo(), d: () => inside && T[S.chosen[0]] && act.fav() }[k]
    if (run && (k === 'k' || inside)) { e.preventDefault(); run() }
    return
  }
  if (e.target.matches('input, select, textarea') && !win.contains(e.target)) return
  if (big && inside) {
    const run = { ' ': pause, k: pause, f: act.full, m: act.mute, n: () => next(1), p: () => next(-1), escape: corner, arrowleft: () => skip(-10), arrowright: () => skip(10) }[k]
    if (run) { e.preventDefault(); wake(); return run() }
  }
  if (e.key === 'Escape') { if (big) corner(); else if (S.panel) act.close(); return }
  if (/^[\p{L}\p{N}]$/u.test(e.key)) { e.preventDefault(); win.classList.add('used'); open(e.key) }
})

// ---- Die Knoepfe unter dem Fenster fuehren etwas vor.
let typing
const show = {
  search() { clearInterval(typing); open(); const word = D.typed; let n = 0; typing = setInterval(() => { if (S.found === null || n >= word.length) return clearInterval(typing); S.found = word.slice(0, ++n); $('.find input').value = S.found; search() }, calm.matches ? 0 : 130) },
  series() { S.found = null; search(); if (S.now && !S.corner) corner(); go('home'); choose('s1'); $('.panel').scrollTop = 0 },
  corner() { S.found = null; search(); play('m8'); setTimeout(() => S.now && corner(), calm.matches ? 0 : 1900) },
  live() { S.found = null; search(); if (S.now && !S.corner) corner(); go('live'); choose(D.channels[1].key) },
}
document.querySelectorAll('[data-show]').forEach(b => b.addEventListener('click', () => { win.classList.add('used'); win.scrollIntoView({ block: 'nearest', behavior: calm.matches ? 'auto' : 'smooth' }); show[b.dataset.show]() }))

win.innerHTML = `<div class="ui"><nav class="side" aria-label="Scart"></nav><div class="main"><div class="top"><button type="button" class="field" data-do="find">${icon('search')}<span>${h(W.typeHint)}</span><kbd>${h(W.ctrlK)}</kbd></button></div><div class="body"></div></div><aside class="panel"></aside></div><div class="film" hidden></div><div class="find" hidden><div><label>${icon('search')}<input type="text" placeholder="${h(W.searchHint)}" aria-label="${h(W.search)}" autocomplete="off" spellcheck="false" maxlength="40"></label><div class="hits"></div></div></div><div class="toast" role="status"></div>`
draw()
win.classList.add('ready')
