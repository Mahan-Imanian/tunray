import type { ReactNode } from 'react'
import { Menu, MenuItem, MenuList, MenuPopover, MenuTrigger } from '@fluentui/react-components'
import { Dismiss16Regular, MoreHorizontal16Regular } from '@fluentui/react-icons'
import { cn } from '@/lib/utils'

type Props = {
  title?: string
  action?: ReactNode
  editing: boolean
  removable?: boolean
  bleed?: boolean
  onRemove?: () => void
  onMove?: (dir: 'left' | 'right' | 'up' | 'down') => void
  onResize?: (dir: 'wider' | 'narrower' | 'taller' | 'shorter') => void
  children: ReactNode
}

const iconBtn = 'grid size-6 cursor-pointer place-items-center rounded-md text-[var(--text-3)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text-1)]'

export function CardShell({ title, action, editing, removable = true, bleed, onRemove, onMove, onResize, children }: Props) {
  const tools = editing && (
    <div className="flex items-center gap-0.5" onMouseDown={(e) => e.stopPropagation()}>
      <Menu positioning="below-end">
        <MenuTrigger disableButtonEnhancement>
          <button type="button" className={iconBtn} aria-label={`Arrange ${title ?? 'card'}`}>
            <MoreHorizontal16Regular />
          </button>
        </MenuTrigger>
        <MenuPopover>
          <MenuList>
            <MenuItem onClick={() => onMove?.('up')}>Move up</MenuItem>
            <MenuItem onClick={() => onMove?.('down')}>Move down</MenuItem>
            <MenuItem onClick={() => onMove?.('left')}>Move left</MenuItem>
            <MenuItem onClick={() => onMove?.('right')}>Move right</MenuItem>
            <MenuItem onClick={() => onResize?.('wider')}>Wider</MenuItem>
            <MenuItem onClick={() => onResize?.('narrower')}>Narrower</MenuItem>
            <MenuItem onClick={() => onResize?.('taller')}>Taller</MenuItem>
            <MenuItem onClick={() => onResize?.('shorter')}>Shorter</MenuItem>
          </MenuList>
        </MenuPopover>
      </Menu>
      {removable && (
        <button type="button" className={iconBtn} aria-label={`Hide ${title}`} onClick={onRemove}>
          <Dismiss16Regular />
        </button>
      )}
    </div>
  )

  return (
    <section className={cn('dash-card card-surface relative flex h-full flex-col overflow-hidden')} aria-label={title}>
      {title ? (
        <div className="flex h-10 shrink-0 items-center gap-2 px-4">
          <h2 className="truncate text-[12.5px] font-medium text-[var(--text-3)]">{title}</h2>
          <div className="ml-auto flex items-center gap-1" onMouseDown={(e) => e.stopPropagation()}>
            {!editing && action}
            {tools}
          </div>
        </div>
      ) : (
        editing && <div className="absolute top-2 right-2 z-10 rounded-lg bg-[var(--surface-pop)] p-0.5 shadow-[var(--shadow-pop)]">{tools}</div>
      )}
      <div className={cn('min-h-0 flex-1', !bleed && 'px-4 pb-4')}>{children}</div>
    </section>
  )
}
