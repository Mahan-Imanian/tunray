import type { ReactNode } from 'react'
import { Button, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Tooltip } from '@fluentui/react-components'
import { Dismiss12Filled, MoreHorizontal20Regular } from '@fluentui/react-icons'
import { Card } from '@/components/ui/card'
import { cn } from '@/lib/utils'

type Props = {
  title?: string
  icon?: ReactNode
  action?: ReactNode
  editing: boolean
  removable?: boolean
  onRemove?: () => void
  onMove?: (dir: 'left' | 'right' | 'up' | 'down') => void
  onResize?: (dir: 'wider' | 'narrower') => void
  className?: string
  children: ReactNode
}

export function CardShell({ title, icon, action, editing, removable = true, onRemove, onMove, onResize, className, children }: Props) {
  return (
    <Card className={cn('dash-card relative h-full gap-0 overflow-hidden rounded-xl border bg-card py-0 shadow-none ring-0', className)}>
      {title && (
        <div className="flex h-11 shrink-0 items-center gap-2 px-4 pt-1">
          {icon && <span className="grid size-5 place-items-center text-[var(--brand-fg)]">{icon}</span>}
          <h2 className="truncate text-[13px] font-semibold text-muted-foreground">{title}</h2>
          <div className="ml-auto flex items-center gap-1" onMouseDown={(e) => e.stopPropagation()}>
            {!editing && action}
            {editing && (
              <Menu>
                <MenuTrigger disableButtonEnhancement>
                  <Button size="small" appearance="subtle" icon={<MoreHorizontal20Regular />} aria-label={`Arrange ${title}`} />
                </MenuTrigger>
                <MenuPopover>
                  <MenuList>
                    <MenuItem onClick={() => onMove?.('up')}>Move up</MenuItem>
                    <MenuItem onClick={() => onMove?.('down')}>Move down</MenuItem>
                    <MenuItem onClick={() => onMove?.('left')}>Move left</MenuItem>
                    <MenuItem onClick={() => onMove?.('right')}>Move right</MenuItem>
                    <MenuItem onClick={() => onResize?.('wider')}>Make wider</MenuItem>
                    <MenuItem onClick={() => onResize?.('narrower')}>Make narrower</MenuItem>
                    {removable && <MenuItem onClick={onRemove}>Hide card</MenuItem>}
                  </MenuList>
                </MenuPopover>
              </Menu>
            )}
            {editing && removable && (
              <Tooltip content="Hide card" relationship="label">
                <Button size="small" appearance="subtle" icon={<Dismiss12Filled />} onClick={onRemove} />
              </Tooltip>
            )}
          </div>
        </div>
      )}
      <div className="min-h-0 flex-1 px-4 pb-4">{children}</div>
    </Card>
  )
}
