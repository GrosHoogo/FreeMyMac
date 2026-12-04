import { RefreshCw } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import type { JournalEntry } from '../bindings/JournalEntry'
import { Button, Pill } from '../components/ui'
import { api } from '../lib/api'

const ACTION_LABEL: Record<string, string> = {
  'app.start': 'Lancement de BroomMyMac',
  'settings.dryRun': 'Mode simulation',
  'plan.start': 'Début d’un plan',
  'plan.end': 'Fin d’un plan',
  uninstall: 'Désinstallation',
  moveToTrash: 'Mise à la Corbeille',
  MoveToTrash: 'Mise à la Corbeille',
  cleanup: 'Nettoyage',
  'startup.enable': 'Activation au démarrage',
  'startup.disable': 'Désactivation au démarrage',
}

const STATUS_TONE: Record<string, 'good' | 'warn' | 'bad' | 'neutral'> = {
  simulated: 'good',
  done: 'good',
  ok: 'neutral',
  refused: 'warn',
  failed: 'bad',
}

type Filter = 'all' | 'sim' | 'real'

export function Journal() {
  const [entries, setEntries] = useState<JournalEntry[]>([])
  const [filter, setFilter] = useState<Filter>('all')

  const refresh = useCallback(() => {
    api.readJournal(300).then(setEntries)
  }, [])
  useEffect(refresh, [refresh])

  const list = entries.filter((e) => filter === 'all' || (filter === 'sim' ? e.dryRun : !e.dryRun))

  return (
    <div className="px-16 pb-32 pt-32">
      <div className="flex items-end justify-between">
        <div>
          <h1 className="text-6xl font-bold tracking-tight text-white">Journal</h1>
          <p className="mt-3 text-xl text-white/60">Toutes les actions de BroomMyMac, de la plus récente à la plus ancienne.</p>
        </div>
        <div className="flex gap-2">
          {(['all', 'sim', 'real'] as Filter[]).map((f) => (
            <Button key={f} variant={filter === f ? 'primary' : 'glass'} onClick={() => setFilter(f)}>
              {{ all: 'Tout', sim: 'Simulations', real: 'Actions réelles' }[f]}
            </Button>
          ))}
          <Button icon={<RefreshCw size={16} />} onClick={refresh} aria-label="Actualiser" />
        </div>
      </div>

      <div className="mt-10 overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] backdrop-blur-xl">
        {list.length === 0 && <p className="p-10 text-center text-white/40">Aucune entrée.</p>}
        {list.map((e, i) => (
          <div key={i} className="flex items-center gap-5 border-b border-white/5 px-6 py-3 last:border-0">
            <span className="w-40 shrink-0 font-mono text-[13px] text-white/40">
              {new Date(e.at).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'medium' })}
            </span>
            <span className="w-56 shrink-0 text-[15px] text-white/85">{ACTION_LABEL[e.action] ?? e.action}</span>
            <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/55">{e.target ?? e.message ?? ''}</span>
            {e.dryRun ? <Pill>simulation</Pill> : <Pill tone="bad">réel</Pill>}
            <Pill tone={STATUS_TONE[e.status] ?? 'neutral'}>{e.status}</Pill>
          </div>
        ))}
      </div>
    </div>
  )
}
