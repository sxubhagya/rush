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

export default function App() {
  const [activeId, setActiveId] = useState<string | null>(null)
  const order = useRef<string[]>([])
  const sessions = useRef<Map<string, Session>>(new Map())
  const initRef = useRef(false)

  const attachIfNeeded = (s: Session) => {
    if (!s.opened && s.el) {
      s.term.open(s.el)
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
      const term = new Terminal({ convertEol: true })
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
    const term = new Terminal({ convertEol: true })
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
        invoke('rush_write', { session: id, data: '\r' }).catch(() => {})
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

    term.onData((data) => {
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

  const closeTab = (id: string) => {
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

  // Keep fitting active terminal on window resize
  useEffect(() => {
    const onResize = () => {
      const s = activeId ? sessions.current.get(activeId) : null
      if (s && s.opened) s.fit.fit()
    }
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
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
          >
            {id.slice(0, 6)}
          </button>
        ))}
        {activeId && (
          <button onClick={() => closeTab(activeId)} style={{ marginLeft: 'auto' }}>
            Close
          </button>
        )}
      </div>

      {/* Keep ALL terminals mounted; hide inactive via CSS. Use a callback ref, not useRef in newTab */}
      <div style={{ flex: 1, position: 'relative' }}>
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
