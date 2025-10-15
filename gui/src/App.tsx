import { useEffect, useRef, useState } from 'react'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { WebLinksAddon } from '@xterm/addon-web-links'
import '@xterm/xterm/css/xterm.css'  // add this for terminal styling
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/tauri'

type SessionId = string

function TerminalView({ session }: { session: SessionId }) {
  const containerRef = useRef<HTMLDivElement>(null)
  const termRef = useRef<Terminal>()
  const fitRef = useRef<FitAddon>()

  useEffect(() => {
    const term = new Terminal({
      cursorBlink: true,
      fontFamily: 'Menlo, Monaco, "Courier New", monospace',
      convertEol: true,
      scrollback: 5000,
    })
    const fit = new FitAddon()
    const links = new WebLinksAddon()
    term.loadAddon(fit)
    term.loadAddon(links)
    termRef.current = term
    fitRef.current = fit
    if (containerRef.current) {
      term.open(containerRef.current)
      fit.fit()
    }

    const unlisten = listen<string>(`rush:data:${session}`, (ev) => {
      term.write(ev.payload)
    })

    const onResize = () => {
      fit.fit()
      const dims = term._core._renderService.dimensions
      // fallback if private API changes; send rows/cols instead
      const cols = term.cols
      const rows = term.rows
      invoke('rush_resize', { session, cols, rows }).catch(() => {})
    }
    window.addEventListener('resize', onResize)

    term.focus()
    term.onData((data) => {
      invoke('rush_write', { session, data }).catch(() => {})
    })

    return () => {
      unlisten.then((u) => u())
      window.removeEventListener('resize', onResize)
      term.dispose()
    }
  }, [session])

  return <div ref={containerRef} id="terminal" />
}

export default function App() {
  const [sessions, setSessions] = useState<SessionId[]>([])
  const [active, setActive] = useState<SessionId | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    // create initial session
    newSession()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  async function newSession() {
    try {
      setError(null)
      const session = await invoke<string>('rush_spawn', {})
      setSessions((s) => [...s, session])
      setActive(session)
    } catch (e: any) {
      console.error('rush_spawn failed:', e)
      setError(`Could not start Rush session. ${e?.message ?? e ?? ''}`)
    }
  }

  async function closeSession(id: SessionId) {
    await invoke('rush_close', { session: id })
    setSessions((s) => s.filter((x) => x !== id))
    if (active === id) setActive(sessions.find((x) => x !== id) || null)
  }

  return (
    <div style={{ height: '100%', display: 'flex', flexDirection: 'column' }}>
      <div className="tabs">
        {sessions.map((id) => (
          <div
            key={id}
            className={"tab" + (active === id ? ' active' : '')}
            onClick={() => setActive(id)}
            title={id}
          >
            {id.slice(0, 6)}
            <span
              style={{ marginLeft: 8, cursor: 'pointer' }}
              onClick={(e) => { e.stopPropagation(); closeSession(id) }}
            >×</span>
          </div>
        ))}
        <div className="tab" onClick={newSession}>+ New</div>
      </div>
      <div className="term-container">
        {active && <TerminalView session={active} />}
        {!active && (
          <div style={{ padding: 16, color: '#111' }}>
            {error ? (
              <>
                <div style={{ color: '#b91c1c', marginBottom: 8 }}>
                  {error}
                </div>
                <div>
                  Tip: Run the desktop app, not just the Vite server. Use "npm run tauri:dev" or "pnpm tauri dev".
                </div>
              </>
            ) : (
              <div>Click "+ New" to start a session.</div>
            )}
          </div>
        )}
      </div>
    </div>
  )
}
