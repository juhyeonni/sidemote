import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = name => readFileSync(new URL(`../src/${name}`, import.meta.url), 'utf8')
const source = read('text.js')
const TEXT = new Function(`${source.slice(0, source.indexOf('// The Mac window is told'))}; return TEXT`)()
// The same in every language.
const NAMES = ['esc', 'tab', 'Mission Control', 'App Exposé']

function englishIn(page) {
  const body = page.slice(page.indexOf('<body>'), page.indexOf('<script'))
  const written = [...body.matchAll(/aria-label="([^"]+)"/g), ...body.matchAll(/>([^<>]+)</g)]
  const called = page.matchAll(/\bt\('([^']+)'/g)
  return [...written, ...called].map(m => m[1].trim()).filter(text => /[a-z]{2}/i.test(text) && !NAMES.includes(text))
}

const used = new Set(['phone.html', 'window.html'].flatMap(name => englishIn(read(name))))

for (const [language, texts] of Object.entries(TEXT)) {
  test(`${language} has every text`, () => {
    assert.deepEqual([...used].filter(text => !texts[text]), [])
  })
  test(`${language} has nothing unused`, () => {
    assert.deepEqual(Object.keys(texts).filter(text => !used.has(text)), [])
  })
  test(`${language} keeps the placeholders`, () => {
    const holes = text => (text.match(/\{\w+\}/g) ?? []).sort()
    for (const [english, text] of Object.entries(texts)) assert.deepEqual(holes(text), holes(english), english)
  })
}
