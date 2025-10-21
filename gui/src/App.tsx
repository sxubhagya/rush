import { useEffect, useRef, useState } from 'react'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { WebLinksAddon } from '@xterm/addon-web-links'
import '@xterm/xterm/css/xterm.css'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/tauri'

type Session = {
  id: string
  term: Terminal
  fit: FitAddon
  el: HTMLDivElement | null
  opened: boolean
  unlisten?: () => void
}

function xtermThemeFromCSS() {
  const cs = getComputedStyle(document.documentElement)
  const pick = (v: string, d: string) => (cs.getPropertyValue(v).trim() || d)
  return {
    background: pick('--bg-accent', '#0f1530'),
    foreground: pick('--fg', '#e6e9ef'),
    black: '#1b1f2e',
    red: '#ff6b6b',
    green: '#7bd88f',
    yellow: '#ffd866',
    blue: '#6aa4ff',
    magenta: '#c792ea',
    cyan: '#89ddff',
    white: '#e6e9ef',
    brightBlack: '#4b5263',
    brightRed: '#ff6b6b',
    brightGreen: '#7bd88f',
    brightYellow: '#ffe082',
    brightBlue: '#9b72ff',
    brightMagenta: '#f07178',
    brightCyan: '#a6e3ff',
    brightWhite: '#ffffff',
  }
}

export default function App() {
  const [activeId, setActiveId] = useState<string | null>(null)
  const order = useRef<string[]>([])
  const sessions = useRef<Map<string, Session>>(new Map())
  const initRef = useRef(false)

  const attachIfNeeded = (s: Session) => {
    if (!s.opened && s.el) {
      s.term.options = {
        convertEol: true,
        cursorBlink: true,
        cursorStyle: 'bar',
        fontFamily: `ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace`,
        fontSize: 13,
        lineHeight: 1.2,
        scrollback: 8000,
        theme: xtermThemeFromCSS(),
      }
      s.term.open(s.el)
      s.fit.fit()
      // tell backend our initial size (helps full-screen apps)
      invoke('rush_resize', { session: s.id, cols: s.term.cols, rows: s.term.rows }).catch(() => {})
      s.term.onResize(({ cols, rows }) => {
        invoke('rush_resize', { session: s.id, cols, rows }).catch(() => {})
      })
      s.opened = true
      s.term.focus()
    }
  }

  const newTab = async () => {
    let sessionId: string
    try {
      sessionId = await invoke<string>('rush_spawn', {})
    } catch (err: any) {
      const id = crypto.randomUUID()
      const term = new Terminal({ convertEol: true, theme: xtermThemeFromCSS() })
      const fit = new FitAddon()
      term.loadAddon(fit)
      term.loadAddon(new WebLinksAddon())
      const session: Session = { id, term, fit, el: null, opened: false }
      sessions.current.set(id, session)
      order.current.push(id)
      setActiveId(id)
      requestAnimationFrame(() => {
        const s = sessions.current.get(id)
        if (s) {
          attachIfNeeded(s)
          s.term.writeln('\x1b[31mFailed to start Rush session\x1b[0m')
          s.term.writeln(String(err))
        }
      })
      return
    }

    const id = sessionId
    const term = new Terminal({ convertEol: true, theme: xtermThemeFromCSS() })
    const fit = new FitAddon()
    term.loadAddon(fit)
    term.loadAddon(new WebLinksAddon())

    const session: Session = { id, term, fit, el: null, opened: false }
    sessions.current.set(id, session)
    order.current.push(id)
    setActiveId(id)

    let gotData = false
    const nudgeTimer = setTimeout(() => {
      if (!gotData) invoke('rush_write', { session: id, data: '\r' }).catch(() => {})
    }, 300)

    const un = await listen<string>(`rush:data:${id}`, (e) => {
      if (!gotData) { gotData = true; clearTimeout(nudgeTimer) }
      term.write(e.payload)
    })
    session.unlisten = () => { clearTimeout(nudgeTimer); un() }

    term.onData((data) => {
      invoke('rush_write', { session: id, data }).catch(() => {})
    })
  }

  const activate = (id: string) => {
    setActiveId(id)
    const s = sessions.current.get(id)
    if (s) {
      attachIfNeeded(s)
      requestAnimationFrame(() => { s.fit.fit(); s.term.focus() })
    }
  }

  const closeTab = (id: string) => {
    const s = sessions.current.get(id)
    if (s) {
      s.unlisten?.()
      s.term.dispose()
      sessions.current.delete(id)
      order.current = order.current.filter((x) => x !== id)
      invoke('rush_close', { session: id }).catch(() => {})
      setActiveId(order.current[0] ?? null)
      if (order.current.length === 0) newTab()
    }
  }

  // Once on mount
  useEffect(() => {
    if (initRef.current) return
    initRef.current = true
    newTab()
  }, [])

  // Fit active terminal on window resize
  useEffect(() => {
    const onResize = () => {
      const s = activeId ? sessions.current.get(activeId) : null
      if (s && s.opened) { s.fit.fit(); invoke('rush_resize', { session: s.id, cols: s.term.cols, rows: s.term.rows }).catch(() => {}) }
    }
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  }, [activeId])

  return (
    <div style={{ height: '100%', display: 'flex', flexDirection: 'column' }}>
      <div className="chrome">
        <div className="left">
          <button className="btn" onClick={() => newTab()}>+ New</button>
          <div className="tablist">
            {order.current.map((id) => (
              <div
                key={id}
                className={`tab ${id === activeId ? 'active' : ''}`}
                onClick={() => activate(id)}
                title={id}
              >
                • {id.slice(0, 6)}
              </div>
            ))}
          </div>
        </div>
        <div className="right">
          <span style={{ color: 'var(--muted)', fontSize: 12 }}>Rush</span>
        </div>
      </div>

      <div className="shell-wrap">
        <div className="term-frame">
          <div className="terms">
            {order.current.map((id) => {
              const s = sessions.current.get(id)!
              return (
                <div
                  key={id}
                  className={`term ${id === activeId ? '' : 'hidden'}`}
                  ref={(node) => {
                    s.el = node
                    if (node) {
                      attachIfNeeded(s)
                      if (id === activeId) requestAnimationFrame(() => s.fit.fit())
                    }
                  }}
                />
              )
            })}
          </div>
          <div className="footer">
            <div>⌘/Ctrl+T: New • ⌘/Ctrl+W: Close</div>
            <div style={{ color: 'var(--brand)' }}>rush</div>
          </div>
        </div>
      </div>
    </div>
  )
}