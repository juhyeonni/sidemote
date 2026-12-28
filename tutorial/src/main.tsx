import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import type { Lang } from './app'
import { Browse, Connect, Move, Present } from './scenes'
import { words } from './words'
import './page.css'

const SCENES = [Connect, Move, Browse, Present]
const query = new URLSearchParams(location.search)
const wanted = query.get('lang') ?? navigator.language.slice(0, 2)

function Page() {
  const [lang, setLang] = useState<Lang>(wanted === 'ko' ? 'ko' : 'en')
  const w = words[lang]
  useEffect(() => { document.documentElement.lang = lang; document.title = w.title }, [lang])
  return (
    <main>
      <header>
        <button lang={lang === 'ko' ? 'en' : 'ko'} onClick={() => setLang(lang === 'ko' ? 'en' : 'ko')}>{lang === 'ko' ? 'English' : '한국어'}</button>
        <h1>{w.title}</h1>
        <p>{w.lead}</p>
        <p className="note">{w.before}</p>
      </header>
      <ol>
        {SCENES.map((Scene, i) => (
          <li key={`${i}${lang}`} id={`step-${i + 1}`}>
            <h2>{w.steps[i][0]}</h2>
            <p>{w.steps[i][1]}</p>
            <Scene lang={lang} />
          </li>
        ))}
      </ol>
      <footer><p>{w.after}</p></footer>
    </main>
  )
}

createRoot(document.getElementById('root')!).render(<StrictMode><Page /></StrictMode>)
