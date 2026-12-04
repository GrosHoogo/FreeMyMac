import { RefreshCw } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import type { JournalEntry } from '../bindings/JournalEntry'
import { Button, Pill } from '../components/ui'
import { api } from '../lib/api'
import { locale, t } from '../i18n'

const ACTION_LABEL: Record<string, string> = {
  'app.start': t('Lancement de BroomMyMac'),
  'settings.dryRun': t('Mode simulation'),
  'plan.start': t('Début d’un plan'),
  'plan.end': t('Fin d’un plan'),
  uninstall: t('Désinstallation'),
  moveToTrash: t('Mise à la Corbeille'),
  MoveToTrash: t('Mise à la Corbeille'),
  EmptyTrash: t('Corbeille vidée'),
  BrewUninstallCask: t('Désinstallation Homebrew'),
  DisableStartup: t('Désactivation au démarrage'),
  EnableStartup: t('Activation au démarrage'),
  cleanup: t('Nettoyage'),
  'scan.apps': t('Analyse des applications'),
  'scan.disk': t('Analyse du disque'),
  'startup.enable': t('Activation au démarrage'),
  'startup.disable': t('Désactivation au démarrage'),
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
          <h1 className="text-6xl font-bold tracking-tight text-white">{t('Journal')}</h1>
          <p className="mt-3 text-xl text-white/60">{t('Toutes les actions de BroomMyMac, de la plus récente à la plus ancienne.')}</p>
        </div>
        <div className="flex gap-2">
          {(['all', 'sim', 'real'] as Filter[]).map((f) => (
            <Button key={f} variant={filter === f ? 'primary' : 'glass'} onClick={() => setFilter(f)}>
              {{ all: t('Tout'), sim: t('Simulations'), real: t('Actions réelles') }[f]}
            </Button>
          ))}
          <Button icon={<RefreshCw size={16} />} onClick={refresh} aria-label={t('Actualiser')} />
        </div>
      </div>

      <div className="mt-10 overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] backdrop-blur-xl">
        {list.length === 0 && <p className="p-10 text-center text-white/40">{t('Aucune entrée.')}</p>}
        {list.map((e, i) => (
          <div key={i} className="flex items-center gap-5 border-b border-white/5 px-6 py-3 last:border-0">
            <span className="w-40 shrink-0 font-mono text-[13px] text-white/40">
              {new Date(e.at).toLocaleString(locale(), { dateStyle: 'short', timeStyle: 'medium' })}
            </span>
            <span className="w-56 shrink-0 text-[15px] text-white/85">{ACTION_LABEL[e.action] ?? e.action}</span>
            <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/55">{e.target ?? e.message ?? ''}</span>
            {e.dryRun ? <Pill>{t('simulation')}</Pill> : <Pill tone="bad">{t('réel')}</Pill>}
            <Pill tone={STATUS_TONE[e.status] ?? 'neutral'}>{e.status}</Pill>
          </div>
        ))}
      </div>
    </div>
  )
}
