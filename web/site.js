// Die gezeichnete Tastatur, der Weg zur passenden Installation und die Knoepfe zum Kopieren.
const board = document.querySelector('.board'), caps = new Map([...board.querySelectorAll('[data-k]')].map(c => [c.dataset.k, c]))
const layers = { watching: JSON.parse(board.dataset.watching), browsing: JSON.parse(board.dataset.browsing) }
let layer = 'watching', byHand = false
function light(name) {
  layer = name
  for (const c of caps.values()) { c.classList.remove('lit'); c.lastChild.textContent = '' }
  for (const [k, what] of layers[name]) { const c = caps.get(k); if (c) { c.classList.add('lit'); c.lastChild.textContent = what } }
  document.querySelectorAll('.keys .switch button').forEach(b => b.setAttribute('aria-pressed', b.dataset.layer === name))
  document.querySelectorAll('.spoken ul').forEach(u => { u.classList.toggle('on', u.dataset.layer === name) })
}
light(layer)
document.querySelectorAll('.keys .switch button').forEach(b => b.addEventListener('click', () => { byHand = b.dataset.layer === 'browsing'; light(b.dataset.layer) }))
const capOf = e => caps.get(e.code === 'ShiftRight' ? 'ShiftR' : e.key.length === 1 ? e.key.toLowerCase() : e.key)
addEventListener('keydown', e => {
  // Wer Strg haelt, sieht gleich, was damit geht.
  if (e.key === 'Control' && layer !== 'browsing') light('browsing')
  capOf(e)?.classList.add('down')
})
const up = e => {
  if (e.key === 'Control' && !byHand && layer === 'browsing') light('watching')
  // Mit Strg gedrueckte Tasten melden das Loslassen nicht immer.
  e.key === 'Control' || !e.key ? caps.forEach(c => c.classList.remove('down')) : capOf(e)?.classList.remove('down')
}
addEventListener('keyup', up)
addEventListener('blur', () => up({}))

// Zeigt nur den Weg fuer das eigene System. Umschalten geht, und ohne JavaScript stehen beide da.
const ways = [...document.querySelectorAll('[data-for]')], systems = [...document.querySelectorAll('[data-system]')]
function choose(system) {
  ways.forEach(w => { w.hidden = w.dataset.for !== system })
  systems.forEach(b => b.setAttribute('aria-pressed', b.dataset.system === system))
}
systems[0].parentElement.hidden = false
document.querySelector('.install').classList.add('one')
systems.forEach(b => b.addEventListener('click', () => choose(b.dataset.system)))
const about = navigator.userAgent, own = /Windows/.test(about) ? 'windows' : /Linux/.test(about) && !/Android/.test(about) ? 'linux' : null
choose(own ?? 'windows')
const get = document.querySelector('.hero .pill')
if (own) get.textContent = get.dataset[own]

const command = document.getElementById('mpv')
document.querySelectorAll('[data-command]').forEach(b => b.addEventListener('click', () => {
  document.querySelectorAll('[data-command]').forEach(o => o.setAttribute('aria-pressed', o === b))
  command.textContent = b.dataset.command
}))
document.querySelectorAll('[data-copy]').forEach(b => {
  const usual = b.textContent
  let back
  b.addEventListener('click', async () => {
    const code = document.getElementById(b.dataset.copy)
    try { await navigator.clipboard.writeText(code.textContent) } catch { getSelection().selectAllChildren(code); return }
    b.textContent = b.dataset.done
    clearTimeout(back); back = setTimeout(() => { b.textContent = usual }, 1600)
  })
})
