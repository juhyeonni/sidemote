import { useMemo, type ReactNode } from 'react'
import { Phone, Stage, Window, useLook, type Act, type Point } from '../kit'
import { MacScreen, PhoneApp, PhoneScreen, SCREEN, type Lang, type Mode } from './app'
import qr from './qr.svg?raw'
import { words } from './words'
import './scenes.css'

const WIDE = { width: 960, height: 600 }
const COMPACT = { below: 700, width: 358, height: 600 }
const TOUCH = { at: { wide: { x: 792, y: 300 }, compact: { x: 179, y: 420 } }, style: 'touch' as const }

type Finger = Point
type Drag = { duration: number; hold?: number; live?: boolean; track?: (t: number) => void }

function onStage<S>(a: Act<S>, at: Finger): Point {
  const r = a.rect('screen')
  return { x: r.x + (at.x / SCREEN.w) * r.width, y: r.y + (at.y / SCREEN.h) * r.height }
}

// A live drag is felt by the app all the way, the others reach it as one quick swipe on release.
async function drag<S>(a: Act<S>, app: PhoneApp, from: Finger, to: Finger, { duration, hold = 0, live, track }: Drag) {
  await a.move(onStage(a, from), { duration: 200 })
  const start = onStage(a, from), end = onStage(a, to)
  const go = (e: number) => Math.max(0, (e - hold) / (1 - hold))
  const path = (e: number) => ({ x: start.x + (end.x - start.x) * go(e), y: start.y + (end.y - start.y) * go(e) })
  if (live) app.start(from)
  await a.drag(end, at => {
    const span = Math.hypot(end.x - start.x, end.y - start.y)
    const t = Math.hypot(at.x - start.x, at.y - start.y) / span
    if (live && t > 0) app.move({ x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t })
    track?.(t)
  }, { duration, path })
  if (live) app.end()
  else app.swipe(from, to)
}

async function tap<S>(a: Act<S>, app: PhoneApp, at: Finger) {
  await a.move(onStage(a, at), { duration: 200 })
  await a.click()
  app.tap(at)
}

// The finger is lifted here, so nobody sees it travel.
async function rest<S>(a: Act<S>) {
  await a.move(TOUCH.at, { duration: 300 })
  await a.wait(500)
}

function Device({ app, lang, mode, connected, children }: { app: PhoneApp; lang: Lang; mode: Mode; connected?: boolean; children?: ReactNode }) {
  const { layout } = useLook()
  return (
    <Phone width={layout === 'compact' ? 165 : 250} dark className="phone">
      <div className="screen" data-target="screen">
        <PhoneScreen app={app} lang={lang} mode={mode} connected={connected} />
        {children}
      </div>
    </Phone>
  )
}

const ARROW = 'M3 3v22l5.2-4.8 3.6 8.6 4.2-1.8-3.6-8.4h7.2z'

function Arrow({ at, second, ring }: { at: Point; second?: boolean; ring?: number }) {
  return (
    <span className="arrow" data-second={second || undefined} style={{ transform: `translate(${at.x}px, ${at.y}px)` }}>
      {Boolean(ring) && <i key={ring} className="ring" />}
      <svg viewBox="0 0 26 34"><path d={ARROW} fill={second ? '#ff7a00' : '#000'} stroke="#fff" strokeWidth="2" strokeLinejoin="round" /></svg>
    </span>
  )
}

const between = (a: Point, b: Point, t: number, bow = 0) => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t + Math.sin(Math.PI * t) * bow })

export function Connect({ lang }: { lang: Lang }) {
  const w = words[lang], app = useMemo(() => new PhoneApp(), [])
  type S = { found: boolean; connected: boolean; open: boolean }
  const initial: S = { found: false, connected: false, open: true }
  const script = async (a: Act<S>) => {
    await a.wait(1100)
    await a.set({ found: true })
    await a.wait(1100)
    await tap(a, app, { x: 236, y: 652 })
    a.mark('connected')
    await a.set({ connected: true })
    await a.wait(4900)
    await a.set({ open: false })
    await a.wait(900)
    await a.set({ connected: false, found: false, open: true })
    await rest(a)
  }
  return (
    <Stage {...WIDE} compact={COMPACT} initial={initial} poster={{ ...initial, found: true }} script={script} cursor={TOUCH} className="scene connect">
      {s => <>
        <div className="mac"><Window title="Sidemote" lightsSize="large" className="app" data-open={s.open}><MacScreen lang={lang} connected={s.connected} /></Window></div>
        <Device app={app} lang={lang} mode="cursor" connected={s.connected}>
          <div className="camera" data-gone={s.connected || undefined}>
            <div className="view" data-found={s.found || undefined}><span dangerouslySetInnerHTML={{ __html: qr }} /><i /><i /><i /><i /></div>
            <b data-found={s.found || undefined}>192.168.0.2</b>
            <small>{w.camera}</small>
          </div>
        </Device>
      </>}
    </Stage>
  )
}

export function Move({ lang }: { lang: Lang }) {
  const w = words[lang], app = useMemo(() => new PhoneApp(), [])
  const REST = { x: 210, y: 400 }, BUTTON = { x: 446, y: 322 }
  type S = { at: Point; asking: boolean; ring: number; pressed: boolean }
  const initial: S = { at: REST, asking: true, ring: 0, pressed: false }
  const script = async (a: Act<S>) => {
    await a.wait(900)
    await drag(a, app, { x: 120, y: 560 }, { x: 290, y: 430 }, { duration: 1300, track: t => a.put({ at: between(REST, BUTTON, t, 14) }) })
    await a.wait(450)
    app.heard = m => { if (m.t === 'click') a.put(s => ({ ring: s.ring + 1, pressed: true })) }
    await tap(a, app, { x: 290, y: 430 })
    a.mark('click')
    await a.wait(160)
    await a.set({ asking: false, pressed: false })
    await a.wait(2100)
    await drag(a, app, { x: 290, y: 430 }, { x: 120, y: 560 }, { duration: 1000, track: t => a.put({ at: between(BUTTON, REST, t, -14) }) })
    await a.wait(300)
    await a.set({ asking: true, ring: 0 })
    await rest(a)
  }
  return (
    <Stage {...WIDE} compact={COMPACT} initial={initial} poster={{ ...initial, at: BUTTON }} script={script} cursor={TOUCH} className="scene">
      {s => <>
        <div className="mac">
          <Window url="film.example" lightsSize="large" className="wide">
            <div className="film" data-asking={s.asking || undefined}>
              <div className="land"><i /><i /><i /></div>
              <div className="track"><i /></div>
              <div className="ask">
                <strong>{w.still}</strong><span>{w.paused}</span>
                <em data-pressed={s.pressed || undefined}>{w.keep}</em>
              </div>
            </div>
          </Window>
          <Arrow at={{ x: 96, y: 130 }} />
          <Arrow at={s.at} second ring={s.ring} />
        </div>
        <Device app={app} lang={lang} mode="cursor" />
      </>}
    </Stage>
  )
}

export function Browse({ lang }: { lang: Lang }) {
  const w = words[lang], app = useMemo(() => new PhoneApp(), [])
  const AT = { x: 536, y: 176 }, DEEP = 250
  type S = { reading: boolean; scroll: number; coasting: boolean; ring: number }
  const initial: S = { reading: false, scroll: 0, coasting: false, ring: 0 }
  const script = async (a: Act<S>) => {
    app.heard = m => {
      if (m.t === 'click') a.put(s => ({ ring: s.ring + 1, reading: true }))
      if (m.t === 'navigate' && m.k === 'back') a.put({ reading: false })
    }
    await a.wait(900)
    await tap(a, app, { x: 200, y: 470 })
    await a.wait(1100)
    a.mark('scroll')
    await a.set({ coasting: false })
    await drag(a, app, { x: 388, y: 610 }, { x: 388, y: 360 }, { duration: 1000, track: t => a.put({ scroll: DEEP * 0.75 * t }) })
    await a.set({ coasting: true, scroll: DEEP })
    await a.wait(1900)
    a.mark('back')
    await drag(a, app, { x: 12, y: 480 }, { x: 230, y: 470 }, { duration: 450 })
    await a.wait(700)
    await a.snap({ scroll: 0, coasting: false, ring: 0 })
    await rest(a)
  }
  return (
    <Stage {...WIDE} compact={COMPACT} initial={initial} poster={{ ...initial, reading: true, scroll: DEEP }} script={script} cursor={TOUCH} className="scene">
      {s => <>
        <div className="mac">
          <Window url="recipes.example" nav lightsSize="large" className="wide">
            <div className="pages" data-reading={s.reading || undefined}>
              <div className="list">
                <strong>{w.recipes}</strong>
                {w.dishes.map(([name, time], i) => <div key={name} className="dish"><i data-dish={i} /><span><b>{name}</b><small>{time}</small></span></div>)}
              </div>
              <div className="article">
                <div data-coasting={s.coasting || undefined} style={{ transform: `translateY(${-s.scroll}px)` }}>
                  <i data-dish="0" /><strong>{w.dishes[0][0]}</strong><p>{w.intro}</p>
                  {w.cook.map((step, i) => <p key={step} className="step"><b>{i + 1}</b>{step}</p>)}
                </div>
              </div>
            </div>
          </Window>
          <Arrow at={AT} second ring={s.ring} />
        </div>
        <Device app={app} lang={lang} mode="cursor" />
      </>}
    </Stage>
  )
}

export function Present({ lang }: { lang: Lang }) {
  const w = words[lang], app = useMemo(() => new PhoneApp(), [])
  const FROM = { x: 250, y: 330 }, TO = { x: 494, y: 226 }
  type S = { mode: Mode; slide: number; pointing: boolean; at: Point }
  const initial: S = { mode: 'cursor', slide: 0, pointing: false, at: FROM }
  const script = async (a: Act<S>) => {
    app.heard = m => {
      if (m.t === 'show') a.put({ mode: m.k as Mode })
      if (m.t === 'key') a.put({ slide: m.k === 'right' ? 1 : 0 })
      if (m.t === 'pointer') a.put({ pointing: Boolean(m.on) })
    }
    await a.wait(900)
    a.mark('modes')
    await drag(a, app, { x: 201, y: 800 }, { x: 201, y: 610 }, { duration: 2000, hold: 0.35, live: true })
    await a.wait(1000)
    a.mark('next')
    await tap(a, app, { x: 300, y: 560 })
    await a.wait(1300)
    await a.set({ at: FROM })
    await drag(a, app, { x: 190, y: 560 }, { x: 310, y: 400 }, { duration: 1700, live: true, track: t => a.put({ at: between(FROM, TO, t, 20) }) })
    await a.wait(900)
    await tap(a, app, { x: 70, y: 560 })
    await a.wait(700)
    await drag(a, app, { x: 201, y: 780 }, { x: 201, y: 850 }, { duration: 260, live: true })
    app.page?.rewind()
    await a.set({ at: FROM })
    await rest(a)
  }
  return (
    <Stage {...WIDE} compact={COMPACT} initial={initial} poster={{ mode: 'present', slide: 1, pointing: true, at: TO }} script={script} cursor={TOUCH} className="scene">
      {s => <>
        <div className="mac">
          <Window title={w.deck} lightsSize="large" className="wide">
            <div className="deck" data-slide={s.slide}>
              <div className="slide"><strong>{w.year}</strong><span>{w.team}</span></div>
              <div className="slide"><strong>{w.tripled}</strong><div className="bars"><i /><i /><i /><i /></div></div>
            </div>
          </Window>
          <span className="laser" data-on={s.pointing || undefined} style={{ transform: `translate(${s.at.x}px, ${s.at.y}px)` }} />
        </div>
        <Device app={app} lang={lang} mode={s.mode} />
      </>}
    </Stage>
  )
}
