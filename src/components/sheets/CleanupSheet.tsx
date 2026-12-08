import { AlertTriangle, Check, Copy, Sparkles, Terminal } from 'lucide-react'
import { useMemo, useState } from 'react'
import { api } from '../../lib/api'
import { selectable } from '../../lib/cleanup'
import { formatBytes, formatRelative } from '../../lib/format'
import { useApp } from '../../store/app'
import type { CleanupCategory, CleanupItem, SimReport } from '../../types/ui'
import { Sheet } from '../Sheet'
import { Button, Checkbox } from '../ui'
import { RunResult, Running } from './RunResult'
import { t } from '../../i18n'
import { Rich } from '../../i18n/Rich'

const MB = 1e6
const YEAR = 365 * 24 * 3600 * 1000

/** Filtres des gros fichiers. */
const FILTERS: { id: string; label: () => string; keep: (i: CleanupItem) => boolean }[] = [
  { id: 'all', label: () => t('Tous'), keep: () => true },
  { id: '500', label: () => t('Plus de 500 Mo'), keep: (i) => i.sizeBytes >= 500 * MB },
  { id: '1000', label: () => t('Plus de 1 Go'), keep: (i) => i.sizeBytes >= 1000 * MB },
  {
    id: 'old',
    label: () => t('Pas ouverts depuis 1 an'),
    keep: (i) => {
      const last = i.openedAt ?? i.modifiedAt
      return last != null && Date.now() - new Date(last).getTime() > YEAR
    },
  },
  { id: 'downloads', label: () => t('Dans Téléchargements'), keep: (i) => i.path.includes('/Downloads/') },
]

function CopyCommand({ command }: { command: string }) {
  const [copied, setCopied] = useState(false)
  return (
    <button
      type="button"
      data-focusable
      onClick={() => {
        navigator.clipboard?.writeText(command).then(() => setCopied(true)).catch(() => {})
      }}
      className="inline-flex items-center gap-2 rounded-xl border border-white/10 bg-black/40 px-3 py-1.5 font-mono text-sm text-white/85 outline-none transition-colors hover:bg-black/60 focus-visible:ring-4 focus-visible:ring-white/40"
    >
      <Terminal size={14} className="text-white/50" />
      {command}
      {copied ? <Check size={14} className="text-emerald-300" /> : <Copy size={14} className="text-white/50" />}
    </button>
  )
}

function Row({ item, checked, onToggle }: { item: CleanupItem; checked: boolean; onToggle: (v: boolean) => void }) {
  const when = item.openedAt
    ? t('ouvert {when}', { when: formatRelative(item.openedAt) })
    : t('modifié {when}', { when: formatRelative(item.modifiedAt) })
  return (
    <li className="flex items-center gap-4 py-3">
      {item.manual ? (
        <span className="size-6 shrink-0" />
      ) : (
        <Checkbox checked={checked} onChange={onToggle} label={item.label} />
      )}
      <div className="min-w-0 flex-1">
        <div className="text-[16px] font-medium text-white">{item.label}</div>
        {item.detail && <div className="text-sm text-white/55">{item.detail}</div>}
        <div className="truncate font-mono text-xs text-white/40">{item.path}</div>
        {item.manual && (
          <div className="mt-2 flex flex-wrap items-center gap-3 text-sm text-white/55">
            {t('À lancer vous-même dans le Terminal :')}
            <CopyCommand command={item.manual} />
          </div>
        )}
      </div>
      <span className="text-sm text-white/40">{when}</span>
      <span className="w-24 text-right font-semibold text-white/85">{formatBytes(item.sizeBytes)}</span>
    </li>
  )
}

export function CleanupSheet({ category }: { category: CleanupCategory }) {
  const close = useApp((s) => s.close)
  const dryRun = useApp((s) => s.settings.dryRun)
  const [checked, setChecked] = useState(
    new Set(category.items.filter((i) => i.preselected && selectable(i)).map((i) => i.id)),
  )
  const [ack, setAck] = useState(false)
  const [filter, setFilter] = useState('all')
  const [phase, setPhase] = useState<'review' | 'running' | 'done'>('review')
  const [report, setReport] = useState<SimReport | null>(null)

  const withFilters = category.id === 'large'
  const visible = useMemo(() => {
    const keep = FILTERS.find((f) => f.id === filter)?.keep ?? (() => true)
    return category.items.filter((i) => !withFilters || keep(i))
  }, [category.items, filter, withFilters])

  // Doublons : un groupe par copie gardée.
  const groups = useMemo(() => {
    if (category.id !== 'duplicates') return null
    const m = new Map<string, CleanupItem[]>()
    for (const i of visible) m.set(i.keep ?? '', [...(m.get(i.keep ?? '') ?? []), i])
    return [...m.entries()]
  }, [category.id, visible])

  const total = category.items.filter((i) => checked.has(i.id)).reduce((s, i) => s + i.sizeBytes, 0)
  const blocked = checked.size === 0 || (category.permanent && !ack)
  const visibleSelectable = visible.filter(selectable)
  const allVisibleChecked = visibleSelectable.length > 0 && visibleSelectable.every((i) => checked.has(i.id))
  const onlyManual = category.items.every((i) => !selectable(i))

  const toggle = (id: string, v: boolean) =>
    setChecked((p) => {
      const n = new Set(p)
      if (v) n.add(id)
      else n.delete(id)
      return n
    })
  const toggleVisible = () =>
    setChecked((p) => {
      const n = new Set(p)
      for (const i of visibleSelectable) {
        if (allVisibleChecked) n.delete(i.id)
        else n.add(i.id)
      }
      return n
    })

  const run = async () => {
    setPhase('running')
    setReport(await api.executeCleanup([...checked]))
    setPhase('done')
  }

  return (
    <Sheet
      title={category.title}
      subtitle={category.description}
      onClose={close}
      footer={
        phase === 'review' ? (
          onlyManual ? (
            <>
              <div className="flex-1" />
              <Button variant="primary" onClick={close}>{t('Terminé')}</Button>
            </>
          ) : (
            <>
              <div className="flex-1 text-white/60">
                <Rich bold="text-xl text-white" text={t('Sélection : <b>{size}</b>', { size: formatBytes(total) })} />
              </div>
              <Button variant="ghost" onClick={close}>{t('Annuler')}</Button>
              <Button
                variant={dryRun ? 'primary' : category.permanent ? 'danger' : 'primary'}
                icon={<Sparkles size={18} />}
                disabled={blocked}
                onClick={run}
              >
                {dryRun ? t('Simuler le nettoyage') : category.permanent ? t('Supprimer définitivement') : t('Mettre à la Corbeille')}
              </Button>
            </>
          )
        ) : phase === 'done' ? (
          <>
            <div className="flex-1" />
            <Button variant="primary" onClick={close}>{t('Terminé')}</Button>
          </>
        ) : null
      }
    >
      {phase === 'running' && <Running label={t('Nettoyage en cours…')} />}
      {phase === 'done' && report && <RunResult report={report} />}
      {phase === 'review' && (
        <>
          {category.permanent && (
            <div className="mb-5 flex items-start gap-3 rounded-2xl bg-red-500/10 p-4 text-red-200">
              <AlertTriangle size={20} className="mt-0.5 shrink-0" />
              <div className="flex-1">
                <p className="font-semibold">{t('Action définitive')}</p>
                <p className="text-sm text-red-200/80">{t('Ces fichiers ne passent pas par la Corbeille et ne pourront pas être récupérés.')}</p>
                <label className="mt-3 flex items-center gap-3 text-sm">
                  <Checkbox checked={ack} onChange={setAck} label={t('Je comprends que c’est définitif')} />
                  {t('Je comprends que c’est définitif')}
                </label>
              </div>
            </div>
          )}

          {(withFilters || visibleSelectable.length > 3) && (
            <div className="mb-3 flex flex-wrap items-center gap-2">
              {withFilters &&
                FILTERS.map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    data-focusable
                    aria-pressed={filter === f.id}
                    onClick={() => setFilter(f.id)}
                    className={`rounded-full px-3.5 py-1.5 text-sm font-semibold outline-none transition-colors focus-visible:ring-4 focus-visible:ring-white/40 ${
                      filter === f.id ? 'bg-white text-black' : 'bg-white/10 text-white/70 hover:bg-white/15 hover:text-white'
                    }`}
                  >
                    {f.label()}
                  </button>
                ))}
              <div className="flex-1" />
              {visibleSelectable.length > 0 && (
                <button
                  type="button"
                  data-focusable
                  onClick={toggleVisible}
                  className="rounded-full px-3 py-1.5 text-sm font-semibold text-white/60 outline-none transition-colors hover:bg-white/10 hover:text-white focus-visible:ring-4 focus-visible:ring-white/40"
                >
                  {allVisibleChecked ? t('Tout décocher') : t('Tout cocher')}
                </button>
              )}
            </div>
          )}

          {visible.length === 0 && <p className="py-8 text-center text-white/45">{t('Aucun fichier ne correspond à ce filtre.')}</p>}

          {groups ? (
            <div className="space-y-4">
              {groups.map(([keep, items]) => (
                <div key={keep} className="rounded-2xl border border-white/10 bg-white/[0.03] px-4">
                  <div className="flex items-center gap-2 border-b border-white/5 py-3 text-sm text-emerald-200/90">
                    <Check size={15} className="shrink-0" />
                    <span className="font-semibold">{t('Gardé :')}</span>
                    <span className="truncate font-mono text-xs text-white/60">{keep}</span>
                  </div>
                  <ul className="divide-y divide-white/5">
                    {items.map((i) => (
                      <Row key={i.id} item={i} checked={checked.has(i.id)} onToggle={(v) => toggle(i.id, v)} />
                    ))}
                  </ul>
                </div>
              ))}
            </div>
          ) : (
            <ul className="divide-y divide-white/5">
              {visible.map((i) => (
                <Row key={i.id} item={i} checked={checked.has(i.id)} onToggle={(v) => toggle(i.id, v)} />
              ))}
            </ul>
          )}
        </>
      )}
    </Sheet>
  )
}
