// Désinstallation en deux temps : aperçu (méthode + restes à valider), puis exécution.

import { Lock, ShieldCheck, Trash2 } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { api } from '../../lib/api'
import { formatBytes } from '../../lib/format'
import { useApp } from '../../store/app'
import type { Leftover, LeftoverKind, SimReport, UninstallMethod, UninstallPreview } from '../../types/ui'
import { Sheet } from '../Sheet'
import { AppIcon } from '../tv/AppIcon'
import { Button, Checkbox, Pill } from '../ui'
import { RunResult, Running } from './RunResult'
import { plural, t } from '../../i18n'
import { Rich } from '../../i18n/Rich'

const KIND_LABEL: Record<LeftoverKind, string> = {
  applicationSupport: t('Données de l’app'),
  caches: t('Caches'),
  preferences: t('Préférences'),
  containers: t('Conteneur'),
  logs: t('Journaux'),
  savedState: t('État des fenêtres'),
  launchAgent: t('Lancement auto'),
  helper: t('Outil privilégié'),
}

function methodLabel(m: UninstallMethod): string {
  switch (m.kind) {
    case 'trash':
      return t('L’app sera placée dans la Corbeille')
    case 'brew':
      return t('Via Homebrew : {cmd}', { cmd: m.command })
    case 'vendor':
      return t('Via le désinstalleur officiel : {name}', { name: m.label })
    case 'launcher':
      return t('Via {name} (désinstallation du jeu)', { name: m.label })
  }
}

type Phase = 'loading' | 'review' | 'running' | 'done' | 'error'

export function UninstallSheet({ appIds }: { appIds: string[] }) {
  const close = useApp((s) => s.close)
  const clearSelection = useApp((s) => s.clearSelection)
  const dryRun = useApp((s) => s.settings.dryRun)
  const [phase, setPhase] = useState<Phase>('loading')
  const [preview, setPreview] = useState<UninstallPreview | null>(null)
  const [checked, setChecked] = useState<Set<string>>(new Set())
  const [report, setReport] = useState<SimReport | null>(null)
  const [error, setError] = useState('')

  useEffect(() => {
    api
      .prepareUninstall(appIds)
      .then((p) => {
        setPreview(p)
        // Seuls les restes à confiance haute sont pré-cochés.
        setChecked(new Set(p.targets.flatMap((tg) => tg.leftovers).filter((l) => l.confidence === 'high').map((l) => l.id)))
        setPhase('review')
      })
      .catch((e) => {
        setError(String(e))
        setPhase('error')
      })
  }, [appIds])

  const total = useMemo(() => {
    if (!preview) return 0
    return preview.targets.reduce(
      (s, tg) => s + (tg.app.sizeBytes ?? 0) + tg.leftovers.filter((l) => checked.has(l.id)).reduce((a, l) => a + l.sizeBytes, 0),
      0,
    )
  }, [preview, checked])

  const toggle = (l: Leftover, v: boolean) =>
    setChecked((prev) => {
      const next = new Set(prev)
      if (v) next.add(l.id)
      else next.delete(l.id)
      return next
    })

  const run = async () => {
    if (!preview) return
    setPhase('running')
    try {
      setReport(await api.executeUninstall(preview.planId, [...checked]))
      clearSelection()
      setPhase('done')
    } catch (e) {
      setError(String(e))
      setPhase('error')
    }
  }

  const count = preview?.targets.length ?? 0
  const footer =
    phase === 'review' ? (
      <>
        <div className="flex-1 text-white/60">
          <Rich bold="text-xl text-white" text={t('À libérer : <b>{size}</b>', { size: formatBytes(total) })} />
        </div>
        <Button variant="ghost" onClick={close}>{t('Annuler')}</Button>
        <Button variant={dryRun ? 'primary' : 'danger'} icon={<Trash2 size={18} />} disabled={count === 0} onClick={run}>
          {dryRun ? t('Simuler la désinstallation') : plural(count, 'Désinstaller {n} app', 'Désinstaller {n} apps')}
        </Button>
      </>
    ) : phase === 'done' || phase === 'error' ? (
      <>
        <div className="flex-1" />
        <Button variant="primary" onClick={close}>{t('Terminé')}</Button>
      </>
    ) : null

  return (
    <Sheet
      title={phase === 'done' ? t('Désinstallation terminée') : t('Désinstaller')}
      subtitle={phase === 'review' ? t('Vérifiez ce qui sera supprimé. Les éléments incertains ne sont pas cochés.') : undefined}
      onClose={close}
      footer={footer}
      width="max-w-4xl"
    >
      {phase === 'loading' && <Running label={t('Recherche des fichiers laissés par ces apps…')} />}
      {phase === 'running' && <Running label={dryRun ? t('Simulation en cours…') : t('Désinstallation en cours…')} />}
      {phase === 'error' && <p className="text-red-300">{error}</p>}
      {phase === 'done' && report && <RunResult report={report} />}

      {phase === 'review' && preview && (
        <div className="flex flex-col gap-6">
          {preview.refused.map(({ app, reason }) => (
            <div key={app.id} className="flex items-center gap-3 rounded-2xl bg-amber-400/10 p-4 text-amber-200">
              <Lock size={18} /> {t('{name} est protégée ({why}) et ne sera pas désinstallée.', { name: app.name, why: reason })}
            </div>
          ))}
          {preview.targets.map((tg) => (
            <section key={tg.app.id} className="rounded-3xl bg-white/[0.05] p-5">
              <div className="flex items-center gap-4">
                <AppIcon app={tg.app} size={56} />
                <div className="min-w-0 flex-1">
                  <div className="text-xl font-semibold text-white">{tg.app.name}</div>
                  <div className="text-sm text-white/50">{methodLabel(tg.method)}</div>
                </div>
                <div className="text-lg font-semibold text-white/85">{formatBytes(tg.app.sizeBytes)}</div>
              </div>
              {tg.leftovers.length > 0 ? (
                <>
                  <p className="mb-2 mt-5 text-sm font-semibold uppercase tracking-widest text-white/35">
                    {t('Restes détectés ({n})', { n: tg.leftovers.length })}
                  </p>
                  <ul className="divide-y divide-white/5">
                    {tg.leftovers.map((l) => (
                      <li key={l.id} className="flex items-center gap-4 py-2.5">
                        <Checkbox checked={checked.has(l.id)} onChange={(v) => toggle(l, v)} label={l.path} />
                        <div className="min-w-0 flex-1">
                          <div className="truncate font-mono text-[13px] text-white/85">{l.path}</div>
                          <div className="text-xs text-white/40">
                            {KIND_LABEL[l.kind]} · {l.reason}
                          </div>
                        </div>
                        {l.needsAdmin && <Pill tone="warn">{t('Mot de passe admin')}</Pill>}
                        <Pill tone={l.confidence === 'high' ? 'good' : 'neutral'}>
                          {l.confidence === 'high' ? t('Sûr') : t('À vérifier')}
                        </Pill>
                        <span className="w-20 text-right text-sm text-white/70">{formatBytes(l.sizeBytes)}</span>
                      </li>
                    ))}
                  </ul>
                </>
              ) : (
                <p className="mt-4 flex items-center gap-2 text-sm text-white/45">
                  <ShieldCheck size={16} /> {t('Aucun reste détecté (géré par son lanceur).')}
                </p>
              )}
            </section>
          ))}
        </div>
      )}
    </Sheet>
  )
}
