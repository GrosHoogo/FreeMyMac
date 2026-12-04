import { Lock, Trash2 } from 'lucide-react'
import { formatBytes, formatRelative } from '../../lib/format'
import { CATEGORY_LABEL } from '../../lib/labels'
import { useApp } from '../../store/app'
import { Sheet } from '../Sheet'
import { AppIcon } from '../tv/AppIcon'
import { Button } from '../ui'
import { locale, t } from '../../i18n'

const SOURCE_LABEL = {
  manual: t('Installée manuellement'),
  appStore: 'Mac App Store',
  homebrew: 'Homebrew',
  steam: 'Steam',
  epic: 'Epic Games',
  pkg: t('Paquet d’installation (.pkg)'),
} as const

/** D'où vient la date de dernière utilisation : on le dit plutôt que de laisser croire. */
const USAGE_SOURCE = {
  spotlight: t('d’après macOS'),
  steam: t('d’après Steam'),
  appFiles: t('estimée d’après ses fichiers'),
} as const

const dateFr = (iso: string | null) =>
  iso ? `${new Date(iso).toLocaleDateString(locale(), { dateStyle: 'long' })} (${formatRelative(iso)})` : t('inconnue')

export function AppDetailSheet({ appId }: { appId: string }) {
  const app = useApp((s) => s.apps.find((a) => a.id === appId))
  const open = useApp((s) => s.open)
  const close = useApp((s) => s.close)
  const toggle = useApp((s) => s.toggleSelected)
  const selected = useApp((s) => s.selection.has(appId))
  if (!app) return null

  const rows: [string, string, boolean?][] = [
    [t('Éditeur'), app.publisher ?? t('inconnu')],
    [t('Version'), app.version ?? t('inconnue')],
    [t('Catégorie'), CATEGORY_LABEL[app.category]],
    [t('Source'), SOURCE_LABEL[app.source]],
    [t('Taille sur le disque'), `${formatBytes(app.sizeBytes)}${app.sizeIsEstimate ? ` (${t('estimée')})` : ''}`],
    [t('Installée le'), dateFr(app.installedAt)],
    [
      t('Dernière utilisation'),
      app.lastUsedAt && app.lastUsedSource
        ? `${dateFr(app.lastUsedAt)} · ${USAGE_SOURCE[app.lastUsedSource]}`
        : dateFr(app.lastUsedAt),
    ],
    [t('Identifiant'), app.bundleId ?? '—', true],
    [t('Emplacement'), app.path, true],
  ]

  return (
    <Sheet
      title={app.name}
      subtitle={app.publisher}
      onClose={close}
      footer={
        <>
          <Button
            variant="danger"
            icon={<Trash2 size={18} />}
            disabled={!!app.protection}
            onClick={() => open({ type: 'uninstall', appIds: [app.id] })}
          >
            {t('Désinstaller…')}
          </Button>
          {!app.protection && (
            <Button onClick={() => toggle(app.id)}>{selected ? t('Retirer de la sélection') : t('Ajouter à la sélection')}</Button>
          )}
          <div className="flex-1" />
          <Button variant="ghost" onClick={close}>{t('Fermer')}</Button>
        </>
      }
    >
      <div className="flex gap-8">
        <AppIcon app={app} size={128} />
        <dl className="grid flex-1 grid-cols-[170px_1fr] gap-x-6 gap-y-2.5 text-[15px]">
          {rows.map(([k, v, mono]) => (
            <div key={k} className="contents">
              <dt className="text-white/45">{k}</dt>
              <dd className={`min-w-0 break-words text-white/90 ${mono ? 'font-mono text-[13px]' : ''}`}>
                {v}
              </dd>
            </div>
          ))}
        </dl>
      </div>
      {app.protection && (
        <div className="mt-6 flex items-center gap-3 rounded-2xl bg-amber-400/10 p-4 text-amber-200">
          <Lock size={18} /> {t('Protégée ({why}) : BroomMyMac ne proposera jamais de la désinstaller.', { why: app.protection })}
        </div>
      )}
    </Sheet>
  )
}
