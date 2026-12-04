import { Check, Lock } from 'lucide-react'
import type { AppInfo } from '../../bindings/AppInfo'
import { shade } from '../../lib/color'
import { formatBytes } from '../../lib/format'
import { useApp } from '../../store/app'
import { AppIcon } from './AppIcon'
import { FocusCard } from './FocusCard'
import { t } from '../../i18n'

type Props = {
  app: AppInfo
  /** Ligne d'information sous le nom (ex. « Pas lancé depuis 1 an »). */
  meta?: string
  size?: 'lg' | 'md'
}

export function AppCard({ app, meta, size = 'lg' }: Props) {
  const open = useApp((s) => s.open)
  const toggle = useApp((s) => s.toggleSelected)
  const selected = useApp((s) => s.selection.has(app.id))
  const accent = app.accentColor ?? '#64748B'
  const dims = size === 'lg' ? 'w-[300px] h-[188px]' : 'w-[240px] h-[150px]'

  return (
    <FocusCard
      accent={accent}
      label={`${app.name}, ${formatBytes(app.sizeBytes)}`}
      className={dims}
      onActivate={() => open({ type: 'app', appId: app.id })}
      onToggle={app.protection ? undefined : () => toggle(app.id)}
      below={
        <div className="mt-3 px-1" style={{ width: size === 'lg' ? 300 : 240 }}>
          <div className="truncate text-[17px] font-semibold text-white">{app.name}</div>
          <div className="truncate text-sm text-white/55">{meta ?? app.publisher ?? '—'}</div>
        </div>
      }
    >
      <div
        className="absolute inset-0"
        style={{
          background: `radial-gradient(120% 90% at 30% 10%, ${shade(accent, -0.05)} 0%, ${shade(accent, -0.55)} 60%, ${shade(accent, -0.8)} 100%)`,
        }}
      />
      <div className="absolute inset-0 grid place-items-center">
        <AppIcon app={app} size={size === 'lg' ? 92 : 72} />
      </div>
      <div className="absolute right-3 top-3 rounded-full bg-black/40 px-2.5 py-1 text-xs font-semibold text-white/90 backdrop-blur-md">
        {formatBytes(app.sizeBytes)}
        {app.sizeIsEstimate && <span className="text-white/50"> · {t('estimée')}</span>}
      </div>
      {app.protection && (
        <div className="absolute left-3 top-3 flex items-center gap-1 rounded-full bg-black/40 px-2.5 py-1 text-xs text-white/80 backdrop-blur-md">
          <Lock size={12} /> {app.protection}
        </div>
      )}
      {selected && (
        <div className="absolute left-3 top-3 grid size-7 place-items-center rounded-full bg-white text-black shadow-lg">
          <Check size={16} strokeWidth={3} />
        </div>
      )}
    </FocusCard>
  )
}
