import { AlertTriangle, Sparkles } from 'lucide-react'
import { useState } from 'react'
import { api } from '../../lib/api'
import { formatBytes, formatRelative } from '../../lib/format'
import { useApp } from '../../store/app'
import type { CleanupCategory, SimReport } from '../../types/ui'
import { Sheet } from '../Sheet'
import { Button, Checkbox } from '../ui'
import { RunResult, Running } from './RunResult'

export function CleanupSheet({ category }: { category: CleanupCategory }) {
  const close = useApp((s) => s.close)
  const dryRun = useApp((s) => s.settings.dryRun)
  const [checked, setChecked] = useState(new Set(category.items.filter((i) => i.preselected).map((i) => i.id)))
  const [ack, setAck] = useState(false)
  const [phase, setPhase] = useState<'review' | 'running' | 'done'>('review')
  const [report, setReport] = useState<SimReport | null>(null)

  const total = category.items.filter((i) => checked.has(i.id)).reduce((s, i) => s + i.sizeBytes, 0)
  const blocked = checked.size === 0 || (category.permanent && !ack)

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
          <>
            <div className="flex-1 text-white/60">
              Sélection : <b className="text-xl text-white">{formatBytes(total)}</b>
            </div>
            <Button variant="ghost" onClick={close}>Annuler</Button>
            <Button
              variant={dryRun ? 'primary' : category.permanent ? 'danger' : 'primary'}
              icon={<Sparkles size={18} />}
              disabled={blocked}
              onClick={run}
            >
              {dryRun ? 'Simuler le nettoyage' : category.permanent ? 'Supprimer définitivement' : 'Mettre à la Corbeille'}
            </Button>
          </>
        ) : phase === 'done' ? (
          <>
            <div className="flex-1" />
            <Button variant="primary" onClick={close}>Terminé</Button>
          </>
        ) : null
      }
    >
      {phase === 'running' && <Running label="Nettoyage en cours…" />}
      {phase === 'done' && report && <RunResult report={report} verb="libérés" />}
      {phase === 'review' && (
        <>
          {category.permanent && (
            <div className="mb-5 flex items-start gap-3 rounded-2xl bg-red-500/10 p-4 text-red-200">
              <AlertTriangle size={20} className="mt-0.5 shrink-0" />
              <div className="flex-1">
                <p className="font-semibold">Action définitive</p>
                <p className="text-sm text-red-200/80">Ces fichiers ne passent pas par la Corbeille et ne pourront pas être récupérés.</p>
                <label className="mt-3 flex items-center gap-3 text-sm">
                  <Checkbox checked={ack} onChange={setAck} label="Je comprends que c'est définitif" />
                  Je comprends que c’est définitif
                </label>
              </div>
            </div>
          )}
          <ul className="divide-y divide-white/5">
            {category.items.map((i) => (
              <li key={i.id} className="flex items-center gap-4 py-3">
                <Checkbox
                  checked={checked.has(i.id)}
                  onChange={(v) =>
                    setChecked((p) => {
                      const n = new Set(p)
                      if (v) n.add(i.id)
                      else n.delete(i.id)
                      return n
                    })
                  }
                  label={i.label}
                />
                <div className="min-w-0 flex-1">
                  <div className="text-[16px] font-medium text-white">{i.label}</div>
                  <div className="truncate font-mono text-xs text-white/40">{i.path}</div>
                </div>
                <span className="text-sm text-white/40">modifié {formatRelative(i.modifiedAt)}</span>
                <span className="w-24 text-right font-semibold text-white/85">{formatBytes(i.sizeBytes)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Sheet>
  )
}
