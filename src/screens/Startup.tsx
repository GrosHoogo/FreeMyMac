import { Info, Lock } from 'lucide-react'
import { useEffect, useState } from 'react'
import { AppIcon } from '../components/tv/AppIcon'
import { Pill, Toggle } from '../components/ui'
import { api } from '../lib/api'
import type { StartupItem, StartupKind } from '../types/ui'
import { plural, t } from '../i18n'

const GROUPS: { kind: StartupKind; title: string; hint: string }[] = [
  { kind: 'loginItem', title: t('Ouverture de session'), hint: t('Apps lancées quand vous vous connectez.') },
  { kind: 'launchAgent', title: t('Agents en arrière-plan'), hint: t('Services d’apps (mises à jour, synchronisation) lancés pour votre compte.') },
  { kind: 'launchDaemon', title: t('Services système'), hint: t('Lancés au démarrage du Mac pour tous les utilisateurs.') },
]

export function Startup() {
  const [items, setItems] = useState<StartupItem[]>([])
  const [busy, setBusy] = useState<string | null>(null)
  const [note, setNote] = useState<{ id: string; text: string; tone: 'good' | 'warn' } | null>(null)

  useEffect(() => {
    api.listStartup().then(setItems)
  }, [])

  const set = async (item: StartupItem, enabled: boolean) => {
    setBusy(item.id)
    setNote(null)
    try {
      const { item: updated, outcome } = await api.setStartupEnabled(item.id, enabled)
      setItems((list) => list.map((i) => (i.id === updated.id ? updated : i)))
      const text =
        outcome.status === 'done'
          ? enabled
            ? t('{name} réactivé. Réglage sauvegardé avant modification.', { name: updated.name })
            : t('{name} désactivé. Réglage sauvegardé avant modification.', { name: updated.name })
          : enabled
            ? t('Simulation : {name} serait réactivé. Rien n’a changé.', { name: item.name })
            : t('Simulation : {name} serait désactivé. Rien n’a changé.', { name: item.name })
      setNote(
        outcome.status === 'done' || outcome.status === 'simulated'
          ? { id: item.id, text, tone: 'good' }
          : { id: item.id, text: outcome.message ?? t('Échec'), tone: 'warn' },
      )
    } catch (e) {
      setNote({ id: item.id, text: String(e), tone: 'warn' })
    } finally {
      setBusy(null)
    }
  }

  const active = items.filter((i) => i.enabled).length

  return (
    <div className="px-16 pb-32 pt-32">
      <h1 className="text-6xl font-bold tracking-tight text-white">{t('Démarrage')}</h1>
      <p className="mt-3 text-xl text-white/60">
        {plural(active, '{n} élément actif sur {total}.', '{n} éléments actifs sur {total}.', { total: items.length })}{' '}
        {t('Désactiver ne supprime rien : vous pouvez réactiver à tout moment.')}
      </p>

      <div className="mt-10 flex max-w-5xl flex-col gap-10">
        {GROUPS.map((g) => {
          const list = items.filter((i) => i.kind === g.kind)
          if (list.length === 0) return null
          return (
            <section key={g.kind}>
              <h2 className="text-2xl font-semibold text-white">{g.title}</h2>
              <p className="mb-4 text-white/45">{g.hint}</p>
              <ul className="overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] backdrop-blur-xl">
                {list.map((i) => (
                  <li key={i.id} className="flex items-center gap-5 border-b border-white/5 px-6 py-4 last:border-0">
                    <AppIcon app={{ name: i.name, icon: null, accentColor: i.accentColor }} size={44} />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2 text-[17px] font-semibold text-white">
                        {i.name}
                        {i.kind === 'launchDaemon' && (
                          <Pill tone="warn">
                            <span className="inline-flex items-center gap-1"><Lock size={11} /> {t('Mot de passe admin')}</span>
                          </Pill>
                        )}
                      </div>
                      <div className="truncate font-mono text-xs text-white/40">{i.path}</div>
                      {note?.id === i.id && (
                        <div className={`mt-1 text-sm ${note.tone === 'good' ? 'text-emerald-300' : 'text-amber-300'}`}>{note.text}</div>
                      )}
                    </div>
                    <span className={`w-16 text-right text-sm ${i.enabled ? 'text-emerald-300' : 'text-white/40'}`}>
                      {i.enabled ? t('Actif') : t('Désactivé')}
                    </span>
                    <Toggle on={i.enabled} disabled={busy === i.id} onChange={(v) => set(i, v)} label={t('{name} au démarrage', { name: i.name })} />
                  </li>
                ))}
              </ul>
            </section>
          )
        })}
        <p className="flex items-start gap-2 text-sm text-white/40">
          <Info size={16} className="mt-0.5 shrink-0" />
          {t('Désactiver passe par launchctl : le fichier reste en place et une copie est gardée avant chaque changement. Les services système demandent le mot de passe administrateur (fenêtre de macOS). En mode simulation, rien ne change.')}
        </p>
      </div>
    </div>
  )
}
