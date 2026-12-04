// Aperçu puis exécution d'une mise à la Corbeille depuis l'explorateur du disque.
// Le plan est construit et vérifié par le backend (garde-fou) ; on n'envoie que son id.

import { AlertTriangle, FlaskConical, Lock, Trash2 } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { TrashPreview } from '../../bindings/TrashPreview'
import { api } from '../../lib/api'
import { formatBytes } from '../../lib/format'
import { useApp } from '../../store/app'
import { useDisk } from '../../store/disk'
import type { SimReport } from '../../types/ui'
import { Sheet } from '../Sheet'
import { RunResult, Running } from '../sheets/RunResult'
import { Button, Pill } from '../ui'

type Phase = 'loading' | 'review' | 'running' | 'done' | 'error'

export function TrashSheet({ paths, onClose }: { paths: string[]; onClose: () => void }) {
  const dryRun = useApp((s) => s.settings.dryRun)
  const forget = useDisk((s) => s.forget)
  const [phase, setPhase] = useState<Phase>('loading')
  const [preview, setPreview] = useState<TrashPreview | null>(null)
  const [report, setReport] = useState<SimReport | null>(null)
  const [error, setError] = useState('')

  useEffect(() => {
    api
      .diskPlanTrash(paths)
      .then((p) => {
        setPreview(p)
        setPhase('review')
      })
      .catch((e) => {
        setError(String(e))
        setPhase('error')
      })
  }, [paths])

  const run = async () => {
    if (!preview) return
    setPhase('running')
    try {
      const r = await api.executePlan(preview.planId)
      const sizes = new Map(preview.actions.map((a) => [a.target, a.sizeBytes ?? 0]))
      setReport({
        dryRun: r.dryRun,
        outcomes: r.outcomes.map((o) => ({ target: o.target, status: o.status, message: o.message })),
        bytes: r.dryRun
          ? r.outcomes.filter((o) => o.status === 'simulated').reduce((s, o) => s + (sizes.get(o.target) ?? 0), 0)
          : r.freedBytes,
      })
      setPhase('done')
      // Seuls les éléments réellement partis sont retirés de l'arbre.
      await forget(r.outcomes.filter((o) => o.status === 'done').map((o) => o.target))
      useDisk.getState().clearSelection()
    } catch (e) {
      setError(String(e))
      setPhase('error')
    }
  }

  const admin = preview?.actions.filter((a) => a.needsAdmin) ?? []
  const allowed = preview?.actions.filter((a) => !a.needsAdmin) ?? []

  return (
    <Sheet
      title="Mettre à la Corbeille"
      subtitle={
        preview ? `${preview.actions.length} élément${preview.actions.length > 1 ? 's' : ''} · ${formatBytes(preview.totalBytes)}` : undefined
      }
      onClose={onClose}
      footer={
        phase === 'review' ? (
          <>
            <div className="flex-1" />
            <Button variant="ghost" onClick={onClose}>Annuler</Button>
            <Button
              variant={dryRun ? 'primary' : 'danger'}
              icon={dryRun ? <FlaskConical size={18} /> : <Trash2 size={18} />}
              disabled={allowed.length === 0}
              onClick={run}
            >
              {dryRun ? 'Simuler' : 'Mettre à la Corbeille'}
            </Button>
          </>
        ) : phase === 'done' || phase === 'error' ? (
          <>
            <div className="flex-1" />
            <Button variant="primary" onClick={onClose}>Terminé</Button>
          </>
        ) : null
      }
    >
      {phase === 'loading' && <Running label="Vérification des éléments choisis…" />}
      {phase === 'running' && <Running label={dryRun ? 'Simulation…' : 'Mise à la Corbeille…'} />}
      {phase === 'error' && <p className="text-red-300">Erreur : {error}</p>}
      {phase === 'done' && report && <RunResult report={report} verb="libérés" />}
      {phase === 'review' && preview && (
        <div className="space-y-5">
          <div
            className={`flex items-start gap-3 rounded-2xl p-4 ${dryRun ? 'bg-emerald-400/10 text-emerald-200' : 'bg-amber-400/10 text-amber-100'}`}
          >
            {dryRun ? <FlaskConical size={20} className="mt-0.5 shrink-0" /> : <AlertTriangle size={20} className="mt-0.5 shrink-0" />}
            <p className="text-sm leading-relaxed">
              {dryRun
                ? 'Mode simulation : rien ne sera déplacé. Vous verrez exactement ce qui se passerait, et tout est inscrit au journal.'
                : 'Les éléments iront dans la Corbeille : vous pourrez les récupérer tant qu’elle n’est pas vidée.'}
            </p>
          </div>

          <ul className="divide-y divide-white/5">
            {allowed.map((a) => (
              <li key={a.id} className="flex items-center gap-4 py-2.5">
                <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/85">{a.target}</span>
                <span className="w-24 text-right font-semibold tabular-nums text-white/85">{formatBytes(a.sizeBytes)}</span>
              </li>
            ))}
          </ul>

          {admin.length > 0 && (
            <div>
              <p className="mb-2 text-sm font-semibold text-white/60">Mot de passe administrateur requis (géré à l’étape 4, sera ignoré)</p>
              <ul className="divide-y divide-white/5">
                {admin.map((a) => (
                  <li key={a.id} className="flex items-center gap-4 py-2">
                    <Pill tone="warn">admin</Pill>
                    <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/55">{a.target}</span>
                    <span className="w-24 text-right text-white/50">{formatBytes(a.sizeBytes)}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {preview.refused.length > 0 && (
            <div>
              <p className="mb-2 text-sm font-semibold text-white/60">Refusés par le garde-fou</p>
              <ul className="divide-y divide-white/5">
                {preview.refused.map((r) => (
                  <li key={r.path} className="flex items-center gap-3 py-2">
                    <Lock size={14} className="shrink-0 text-amber-300" />
                    <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/55">{r.path}</span>
                    <span className="text-sm text-amber-200/80">{r.reason}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </Sheet>
  )
}
