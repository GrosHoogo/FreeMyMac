import { Lock, Trash2 } from 'lucide-react'
import { formatBytes, formatRelative } from '../../lib/format'
import { CATEGORY_LABEL } from '../../lib/labels'
import { useApp } from '../../store/app'
import { Sheet } from '../Sheet'
import { AppIcon } from '../tv/AppIcon'
import { Button } from '../ui'

const SOURCE_LABEL = {
  manual: 'Installée manuellement',
  appStore: 'Mac App Store',
  homebrew: 'Homebrew',
  steam: 'Steam',
  epic: 'Epic Games',
  pkg: 'Paquet d’installation (.pkg)',
} as const

/** D'où vient la date de dernière utilisation : on le dit plutôt que de laisser croire. */
const USAGE_SOURCE = {
  spotlight: 'd’après macOS',
  steam: 'd’après Steam',
  appFiles: 'estimée d’après ses fichiers',
} as const

const dateFr = (iso: string | null) =>
  iso ? `${new Date(iso).toLocaleDateString('fr-FR', { dateStyle: 'long' })} (${formatRelative(iso)})` : 'inconnue'

export function AppDetailSheet({ appId }: { appId: string }) {
  const app = useApp((s) => s.apps.find((a) => a.id === appId))
  const open = useApp((s) => s.open)
  const close = useApp((s) => s.close)
  const toggle = useApp((s) => s.toggleSelected)
  const selected = useApp((s) => s.selection.has(appId))
  if (!app) return null

  const rows: [string, string][] = [
    ['Éditeur', app.publisher ?? 'inconnu'],
    ['Version', app.version ?? 'inconnue'],
    ['Catégorie', CATEGORY_LABEL[app.category]],
    ['Source', SOURCE_LABEL[app.source]],
    ['Taille sur le disque', `${formatBytes(app.sizeBytes)}${app.sizeIsEstimate ? ' (estimée)' : ''}`],
    ['Installée le', dateFr(app.installedAt)],
    [
      'Dernière utilisation',
      app.lastUsedAt && app.lastUsedSource
        ? `${dateFr(app.lastUsedAt)} · ${USAGE_SOURCE[app.lastUsedSource]}`
        : dateFr(app.lastUsedAt),
    ],
    ['Identifiant', app.bundleId ?? '—'],
    ['Emplacement', app.path],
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
            Désinstaller…
          </Button>
          {!app.protection && (
            <Button onClick={() => toggle(app.id)}>{selected ? 'Retirer de la sélection' : 'Ajouter à la sélection'}</Button>
          )}
          <div className="flex-1" />
          <Button variant="ghost" onClick={close}>Fermer</Button>
        </>
      }
    >
      <div className="flex gap-8">
        <AppIcon app={app} size={128} />
        <dl className="grid flex-1 grid-cols-[170px_1fr] gap-x-6 gap-y-2.5 text-[15px]">
          {rows.map(([k, v]) => (
            <div key={k} className="contents">
              <dt className="text-white/45">{k}</dt>
              <dd className={`min-w-0 break-words text-white/90 ${k === 'Emplacement' || k === 'Identifiant' ? 'font-mono text-[13px]' : ''}`}>
                {v}
              </dd>
            </div>
          ))}
        </dl>
      </div>
      {app.protection && (
        <div className="mt-6 flex items-center gap-3 rounded-2xl bg-amber-400/10 p-4 text-amber-200">
          <Lock size={18} /> Protégée ({app.protection}) : BroomMyMac ne proposera jamais de la désinstaller.
        </div>
      )}
    </Sheet>
  )
}
