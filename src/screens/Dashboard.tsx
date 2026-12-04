import { useMemo } from 'react'
import { AppCard } from '../components/tv/AppCard'
import { CardRow } from '../components/tv/CardRow'
import { HeroBanner } from '../components/tv/HeroBanner'
import { Overview } from '../components/tv/Overview'
import { formatRelative } from '../lib/format'
import { rows, suggestions } from '../lib/insights'
import { useApp } from '../store/app'
import { t } from '../i18n'

export function Dashboard() {
  const apps = useApp((s) => s.apps)
  const disk = useApp((s) => s.disk)
  const open = useApp((s) => s.open)
  const go = useApp((s) => s.go)
  const cleanup = useApp((s) => s.cleanup)
  const cleanupLoading = useApp((s) => s.cleanupLoading)
  const fda = useApp((s) => s.status.fullDiskAccess)

  const sugg = useMemo(() => suggestions(apps, undefined, fda), [apps, fda])
  const r = useMemo(() => rows(apps, undefined, fda), [apps, fda])
  const appsPart = sugg.reduce((s, x) => s + (x.app.sizeBytes ?? 0), 0)
  // Seuls les éléments sûrs (cochés par défaut, hors Corbeille) comptent dans l'estimation.
  const cleanupPart = cleanup
    .filter((c) => !c.permanent)
    .flatMap((c) => c.items)
    .filter((i) => i.preselected)
    .reduce((s, i) => s + i.sizeBytes, 0)

  return (
    <div className="pb-24">
      <HeroBanner
        reclaimable={appsPart + cleanupPart}
        appsPart={appsPart}
        cleanupPart={cleanupPart}
        cleanupLoading={cleanupLoading}
        disk={disk}
        onReview={() => open({ type: 'suggestions' })}
        onClean={() => go('cleanup')}
      />

      <Overview sugg={sugg} cleanupPart={cleanupPart} />

      <CardRow title={t('Probablement inutiles')} subtitle={t('La raison est affichée sous chaque app')} empty={t('Aucune suggestion : tout semble utilisé.')}>
        {sugg.map((s) => (
          <AppCard key={s.app.id} app={s.app} meta={s.reasons[0]} />
        ))}
      </CardRow>

      <CardRow title={t('Les plus lourdes')}>
        {r.heaviest.map((a) => (
          <AppCard key={a.id} app={a} meta={a.publisher ?? undefined} />
        ))}
      </CardRow>

      <CardRow
        title={t('Jamais utilisées')}
        subtitle={
          fda
            ? t('Aucune ouverture détectée')
            : t('Aucune ouverture détectée · apps App Store ignorées sans l’accès complet au disque')
        }
        empty={t('Toutes les apps ont été ouvertes au moins une fois.')}
      >
        {r.neverUsed.map((a) => (
          <AppCard key={a.id} app={a} meta={t('Installée {when}', { when: formatRelative(a.installedAt) })} />
        ))}
      </CardRow>

      <CardRow title={t('Jeux')} empty={t('Aucun jeu Steam ou Epic détecté.')}>
        {r.games.map((a) => (
          <AppCard
            key={a.id}
            app={a}
            meta={a.lastUsedAt ? t('Lancé {when}', { when: formatRelative(a.lastUsedAt) }) : t('Dernière partie : inconnue')}
          />
        ))}
      </CardRow>

      <CardRow title={t('Récemment installées')} subtitle={t('Au cours des 12 derniers mois')}>
        {r.recent.map((a) => (
          <AppCard key={a.id} app={a} meta={t('Installée {when}', { when: formatRelative(a.installedAt) })} />
        ))}
      </CardRow>
    </div>
  )
}
