import { useEffect, useState } from 'react'
import { Command } from 'cmdk'
import { AnimatePresence, motion } from 'motion/react'
import { SERVERS } from '@/data'

type Props = {
  connected: boolean
  onToggle: () => void
  onSelect: (id: string) => void
  onEdit: () => void
  onTheme: () => void
}

function Kbd({ children }: { children: string }) {
  return <kbd className="grid h-5 min-w-5 place-items-center rounded-[5px] border border-[var(--border-1)] bg-[var(--surface-2)] px-1 font-sans text-[11px] text-[var(--text-2)]">{children}</kbd>
}

export function CommandPalette({ connected, onToggle, onSelect, onEdit, onTheme }: Props) {
  const [open, setOpen] = useState(false)

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setOpen((o) => !o)
      }
      if (e.key === 'Escape') setOpen(false)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const run = (fn: () => void) => {
    fn()
    setOpen(false)
  }

  const item = 'flex h-10 cursor-pointer items-center gap-3 rounded-lg px-3 text-[13.5px] text-[var(--text-1)] data-[selected=true]:bg-[var(--surface-3)]'

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex h-8 w-64 items-center gap-2 rounded-lg border border-[var(--border-1)] bg-[var(--surface-1)] px-3 text-[13px] text-[var(--text-3)] transition-colors hover:border-[var(--border-2)] hover:text-[var(--text-2)]"
      >
        Search servers and actions
        <span className="ml-auto flex gap-1">
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            className="fixed inset-0 z-50 grid place-items-start justify-center bg-black/40 pt-[14vh]"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.12 }}
            onMouseDown={() => setOpen(false)}
          >
            <motion.div
              onMouseDown={(e) => e.stopPropagation()}
              initial={{ opacity: 0, scale: 0.97, y: -6 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.98 }}
              transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
              className="w-[560px] overflow-hidden rounded-xl border border-[var(--border-2)] bg-[var(--surface-pop)] shadow-[var(--shadow-pop)] backdrop-blur-xl"
            >
              <Command label="Command menu" loop>
                <Command.Input autoFocus placeholder="Type a server, country or action" className="h-12 w-full border-b border-[var(--border-1)] bg-transparent px-4 text-[14px] text-[var(--text-1)] outline-none placeholder:text-[var(--text-3)]" />
                <Command.List className="max-h-[340px] overflow-auto p-2">
                  <Command.Empty className="px-3 py-6 text-center text-[13px] text-[var(--text-3)]">Nothing matches.</Command.Empty>
                  <Command.Group heading="Actions" className="[&_[cmdk-group-heading]]:px-3 [&_[cmdk-group-heading]]:py-1.5 [&_[cmdk-group-heading]]:text-[12px] [&_[cmdk-group-heading]]:text-[var(--text-3)]">
                    <Command.Item className={item} onSelect={() => run(onToggle)}>
                      {connected ? 'Disconnect' : 'Connect'}
                      <span className="ml-auto flex gap-1"><Kbd>Ctrl</Kbd><Kbd>⏎</Kbd></span>
                    </Command.Item>
                    <Command.Item className={item} onSelect={() => run(onEdit)}>Edit Home layout</Command.Item>
                    <Command.Item className={item} onSelect={() => run(onTheme)}>Switch light / dark</Command.Item>
                  </Command.Group>
                  <Command.Group heading="Servers" className="[&_[cmdk-group-heading]]:px-3 [&_[cmdk-group-heading]]:py-1.5 [&_[cmdk-group-heading]]:text-[12px] [&_[cmdk-group-heading]]:text-[var(--text-3)]">
                    {SERVERS.map((s) => (
                      <Command.Item key={s.id} value={`${s.name} ${s.city} ${s.country} ${s.transport}`} className={item} onSelect={() => run(() => onSelect(s.id))}>
                        <span className="grid h-[18px] min-w-[26px] place-items-center rounded-[5px] border border-[var(--border-1)] text-[10.5px] font-semibold text-[var(--text-2)]">{s.country}</span>
                        <span className="font-medium">{s.name}</span>
                        <span className="truncate text-[var(--text-3)]">{s.city} · {s.transport}</span>
                        <span className="num ml-auto text-[12.5px] text-[var(--text-2)]">{s.delay == null ? 'Timeout' : `${s.delay} ms`}</span>
                      </Command.Item>
                    ))}
                  </Command.Group>
                </Command.List>
              </Command>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  )
}
