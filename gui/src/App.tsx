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

// Build xterm colors from CSS variables defined in index.html
type ThemeKey = 'default' | 'dark' | 'dark-professional' | 'light-minimal' | 'nord' | 'dracula'
function xtermThemeFromCSS() {
  const cs = getComputedStyle(document.documentElement)
  const pick = (name: string, fb: string) => cs.getPropertyValue(name).trim() || fb
  return {
    background: pick('--bg-accent', '#0f1530'),
    foreground: pick('--fg', '#e6e9ef'),
    black: '#1b1f2e',
    red: '#ff6b6b',
    green: '#7bd88f',
    yellow: '#ffd866',
    blue: pick('--brand-2', '#6aa4ff'),
    magenta: pick('--brand', '#9b72ff'),
    cyan: '#89ddff',
    white: pick('--fg', '#e6e9ef'),
    brightBlack: '#4b5263',
    brightRed: '#ff6b6b',
    brightGreen: '#7bd88f',
    brightYellow: '#ffe082',
    brightBlue: pick('--brand-2', '#9b72ff'),
    brightMagenta: pick('--brand', '#b57edc'),
    brightCyan: '#a6e3ff',
    brightWhite: '#ffffff',
  }
}

export default function App() {
  const [activeId, setActiveId] = useState<string | null>(null)
  const order = useRef<string[]>([])
  const sessions = useRef<Map<string, Session>>(new Map())
  const initRef = useRef(false)
  const containerRef = useRef<HTMLDivElement | null>(null)

  // Theme state persisted in localStorage
  const [theme, setTheme] = useState<ThemeKey>(() => (localStorage.getItem('rush-theme') as ThemeKey) || 'default')

  // Apply theme to <html> and re-theme terminals
  useEffect(() => {
    const root = document.documentElement
    root.classList.remove('dark')
    root.removeAttribute('data-theme')
    if (theme === 'dark') root.classList.add('dark')
    else if (theme !== 'default') root.setAttribute('data-theme', theme)
    localStorage.setItem('rush-theme', theme)
    const xt = xtermThemeFromCSS()
    sessions.current.forEach((s) => {
      if (s.opened) s.term.options.theme = xt
    })
  }, [theme])

  const attachIfNeeded = (s: Session) => {
    if (!s.opened && s.el) {
      s.term.open(s.el)
      s.term.options.theme = xtermThemeFromCSS()
      s.fit.fit()
      s.opened = true
      s.term.focus()
    }
  }

  const newTab = async () => {
    // spawn rush in backend and get the actual session id it uses
    let sessionId: string
    try {
      sessionId = await invoke<string>('rush_spawn', {})
    } catch (err: any) {
      // show an error tab so user sees what went wrong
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
          s.term.writeln('[31mFailed to start Rush session[0m')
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

    // wire I/O for this session id
let gotData = false
const nudgeTimer = setTimeout(() => {
  if (!gotData) {
    invoke('rush_write', { session: id, data: '\n' }).catch(() => {})
  }
}, 300)

    const un = await listen<string>(`rush:data:${id}`, (e) => {
      if (!gotData) {
        gotData = true
        clearTimeout(nudgeTimer)
      }
      term.write(e.payload)
    })
      session.unlisten = () => { clearTimeout(nudgeTimer); un() }
  
      term.onData((data: string) => {
        invoke('rush_write', { session: id, data }).catch(() => {})
      })
    }
  
    const activate = (id: string) => {
        setActiveId(id)
        const s = sessions.current.get(id)
        if (s) {
          attachIfNeeded(s)
          requestAnimationFrame(() => {
            s.fit.fit()
            s.term.focus()
          })
        }
      }

      const activateNext = (): void => {
        if (!activeId || order.current.length === 0) return
        const idx = order.current.indexOf(activeId)
        const next = order.current[(idx + 1) % order.current.length]
        activate(next)
      }

      const activatePrev = (): void => {
        if (!activeId || order.current.length === 0) return
        const idx = order.current.indexOf(activeId)
        const prev = order.current[(idx - 1 + order.current.length) % order.current.length]
        activate(prev)
      }

      const closeTab = (id: string): void => {
        const s = sessions.current.get(id)
        if (s) {
          s.unlisten?.()
          s.term.dispose()
          sessions.current.delete(id)
          order.current = order.current.filter((x) => x !== id)
          invoke('rush_close', { session: id }).catch(() => {})
          setActiveId(order.current[0] ?? null)
          // If all tabs are closed, create exactly one new tab
          if (order.current.length === 0) {
            // avoid awaiting; kick off creation of a single replacement tab
            newTab()
          }
        }
      }

      // Initialize exactly once on mount (guard handles React StrictMode double-effect in dev)
      useEffect(() => {
        if (initRef.current) return
        initRef.current = true
        newTab()
      }, [])

      // Keyboard shortcuts: Ctrl/Cmd+T (new tab), Ctrl/Cmd+W (close), Ctrl/Cmd+Tab & Ctrl/Cmd+Shift+Tab (cycle)
      useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
          const ctrlOrCmd = e.ctrlKey || e.metaKey
          if (!ctrlOrCmd) return

          const key = e.key.toLowerCase()
          if (key === 't') {
            e.preventDefault()
            newTab()
          } else if (key === 'w') {
            e.preventDefault()
            if (activeId) closeTab(activeId)
          } else if (e.key === 'tab') {
            e.preventDefault()
            if (e.shiftKey) activatePrev()
            else activateNext()
          }
        }

        window.addEventListener('keydown', onKeyDown)
        return () => window.removeEventListener('keydown', onKeyDown)
      }, [activeId])

      // Fit active terminal on window/container resize (rAF-throttled)
      useEffect(() => {
        let raf: number | null = null

        const fitActive = () => {
          const s = activeId ? sessions.current.get(activeId) : null
          if (s && s.opened) s.fit.fit()
        }

        const onResize = () => {
          if (raf) cancelAnimationFrame(raf)
          raf = requestAnimationFrame(fitActive)
        }

        window.addEventListener('resize', onResize)

        // Also observe the terminal container for size changes
        let ro: ResizeObserver | null = null
        if ('ResizeObserver' in window) {
          ro = new ResizeObserver(() => onResize())
          if (containerRef.current) ro.observe(containerRef.current)
        }

        return () => {
          if (raf) cancelAnimationFrame(raf)
          window.removeEventListener('resize', onResize)
          ro?.disconnect()
        }
      }, [activeId])

      return (
        <div style={{ height: '100vh', display: 'flex', flexDirection: 'column' }}>
          <div style={{ display: 'flex', gap: 8, padding: 8, background: '#2d3748', color: '#fff' }}>
            <button onClick={() => newTab()}>+ New</button>
            {order.current.map((id) => (
              <button
                key={id}
                onClick={() => activate(id)}
                style={{ background: id === activeId ? '#4a5568' : '#2d3748', color: '#fff' }}
                title={id}
              >
                {id.slice(0, 6)}
              </button>
            ))}

            <div style={{ marginLeft: 'auto', display: 'flex', alignItems: 'center', gap: 8 }}>
              <label htmlFor="theme" style={{ fontSize: 12, opacity: 0.9 }}>Theme</label>
              <select
                id="theme"
                value={theme}
                onChange={(e) => setTheme(e.target.value as ThemeKey)}
                style={{ background: '#1f2937', color: '#fff', border: '1px solid #4a5568', borderRadius: 6, padding: '4px 6px' }}
              >
                <option value="default">default</option>
                <option value="dark">dark</option>
                <option value="dark-professional">dark-professional</option>
                <option value="light-minimal">light-minimal</option>
                <option value="nord">nord</option>
                <option value="dracula">dracula</option>
              </select>
            </div>
            {activeId && (
              <button onClick={() => closeTab(activeId)}>
                Close
              </button>
            )}
          </div>

          {/* Keep ALL terminals mounted; hide inactive via CSS. Use a callback ref, not useRef in newTab */}
          <div ref={containerRef} style={{ flex: 1, position: 'relative' }}>
            {order.current.map((id) => {
              const s = sessions.current.get(id)!
              return (
                <div
                  key={id}
                  ref={(node) => {
                    s.el = node
                    if (node) {
                      attachIfNeeded(s)
                      if (id === activeId) requestAnimationFrame(() => s.fit.fit())
                    }
                  }}
                  style={{
                    position: 'absolute',
                    inset: 0,
                    display: id === activeId ? 'block' : 'none',
                  }}
                />
              )
            })}
          </div>
        </div>
      )
}
