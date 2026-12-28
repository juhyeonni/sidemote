import { useEffect, useRef } from 'react'
import tokens from '../../src/tokens.css?raw'
import text from '../../src/text.js?raw'
import phonePage from '../../src/phone.html?raw'
import windowPage from '../../src/window.html?raw'
import qr from './qr.svg?raw'

// The two real screens of Sidemote, running from the app's own source. Only the socket is missing:
// what the phone page would send to a Mac is handed to the scene instead.

export type Lang = 'ko' | 'en'
export type Mode = 'cursor' | 'keyboard' | 'present' | 'media'
export type Sent = { t: string; k?: string; on?: boolean }
export const SCREEN = { w: 402, h: 874 }

const DARK = '(prefers-color-scheme: dark)'

function page(source: string, lang: Lang, dark: boolean, before: string, after = '') {
  return source
    .replace('<html lang="en">', `<html lang="en" data-lang="${lang}">`)
    .replace('<head>', () => `<head><script>${before}</script>`)
    .replace('/* tokens */', () => tokens.replace(DARK, dark ? 'all' : 'not all'))
    .replaceAll(DARK, dark ? 'all' : 'not all')
    .replace('/* text */', () => text)
    .replace('/* noise */', '')
    .replace('data:video/mp4;base64,/* awake */', '')
    .replaceAll('env(safe-area-inset-top)', '62px')
    .replaceAll('env(safe-area-inset-bottom)', '26px')
    .replaceAll(/env\(safe-area-inset-(left|right)\)/g, '0px')
    .replace('</body>', () => `<script>${after}</script></body>`)
}

const MEMORY = `const kept = {}
Object.defineProperty(window, 'localStorage', { value: { getItem: k => kept[k] ?? null, setItem: (k, v) => { kept[k] = String(v) } } })
HTMLElement.prototype.focus = () => {}`

const BRIDGE = `transmit = text => window.heard?.(JSON.parse(text))
window.enter = next => { ready = true; document.body.classList.add('on', 'quiet'); if (next !== mode) setMode(next) }
window.greet = () => setReady(true)
window.leave = () => { ready = false; mode = 'cursor'; showMode(); document.body.classList.remove('on', 'quiet') }
window.rewind = () => { setClock(false, 0) }`

type PhoneWindow = Window & { heard?: (m: Sent) => void; enter(mode: Mode): void; greet(): void; leave(): void; rewind(): void }
type Finger = { x: number; y: number }

/** The finger on the real phone page, in its own points. */
export class PhoneApp {
  frame: HTMLIFrameElement | null = null
  heard: (m: Sent) => void = () => {}
  private down: Element | null = null
  private pressed: HTMLElement | null = null

  get page() { return this.frame?.contentWindow as PhoneWindow | null }

  private fire(type: string, at: Finger | null) {
    const page = this.page as (Window & typeof globalThis) | null
    if (!page || !this.down) return true
    const touches = at ? [{ identifier: 1, clientX: at.x, clientY: at.y }] : []
    return this.down.dispatchEvent(Object.assign(new page.Event(type, { bubbles: true, cancelable: true }), { touches }))
  }
  start(at: Finger) {
    const doc = this.frame?.contentDocument
    this.down = doc?.elementFromPoint(at.x, at.y) ?? null
    this.pressed = this.down?.closest<HTMLElement>('#deck button') ?? null
    if (this.pressed) this.pressed.style.opacity = '.5'
    this.fire('touchstart', at)
  }
  move(at: Finger) { this.fire('touchmove', at); this.release() }
  end() {
    const wanted = this.fire('touchend', null)
    const button = this.pressed
    this.release()
    if (wanted) button?.click()
    this.down = null
  }
  private release() { if (this.pressed) this.pressed.style.opacity = ''; this.pressed = null }
  tap(at: Finger) { this.start(at); this.end() }
  swipe(from: Finger, to: Finger) {
    this.start(from)
    for (let i = 1; i <= 8; i++) this.move({ x: from.x + ((to.x - from.x) * i) / 8, y: from.y + ((to.y - from.y) * i) / 8 })
    this.end()
  }
}

export function PhoneScreen({ app, lang, mode, connected = true }: { app: PhoneApp; lang: Lang; mode: Mode; connected?: boolean }) {
  const greeted = useRef(false)
  const wanted = useRef({ mode, connected })
  wanted.current = { mode, connected }
  const sync = (loading: boolean) => {
    const page = app.page
    if (!page?.enter) return
    page.heard = m => app.heard(m)
    const { mode, connected } = wanted.current
    if (!connected) page.leave()
    else if (!loading && !greeted.current) page.greet()
    else if (page.document.body.dataset.mode !== mode || loading) page.enter(mode)
    greeted.current = connected
  }
  useEffect(() => sync(false), [mode, connected])
  return (
    <iframe
      ref={el => { app.frame = el }} onLoad={() => sync(true)} tabIndex={-1} aria-hidden title="Sidemote"
      className="real" style={{ width: SCREEN.w, height: SCREEN.h }} srcDoc={page(phonePage, lang, true, MEMORY, BRIDGE)}
    />
  )
}

type MacWindow = Window & { render(state: object): void; countdown(seconds: number): void }

export function MacScreen({ lang, connected }: { lang: Lang; connected: boolean }) {
  const frame = useRef<HTMLIFrameElement>(null)
  const show = () => {
    const page = frame.current?.contentWindow as MacWindow | null
    if (!page?.render) return
    page.render({ trusted: true, online: true, allowed: true, devices: connected ? ['iPhone · 192.168.0.7'] : [], qr })
    if (connected) page.countdown(5)
  }
  useEffect(show, [connected])
  return (
    <iframe
      ref={frame} onLoad={show} tabIndex={-1} aria-hidden title="Sidemote" className="real"
      style={{ width: 340, height: 460 }} srcDoc={page(windowPage, lang, false, 'window.ipc = { postMessage() {} }')}
    />
  )
}
