import { Archive, Beer, Database, Download, FileText, Hammer, Trash } from 'lucide-react'
import { FocusCard } from '../components/tv/FocusCard'
import { shade } from '../lib/color'
import { formatBytes } from '../lib/format'
import { useApp } from '../store/app'
import type { CleanupCategory } from '../types/ui'
import { t } from '../i18n'
import { Rich } from '../i18n/Rich'

const ICONS: Record<CleanupCategory['icon'], typeof Archive> = {
  caches: Database,
  logs: FileText,
  trash: Trash,
  downloads: Download,
  xcode: Hammer,
  large: Archive,
  brew: Beer,
}

export function Cleanup() {
  const cats = useApp((s) => s.cleanup)
  const loading = useApp((s) => s.cleanupLoading)
  const fda = useApp((s) => s.status.fullDiskAccess)
  const open = useApp((s) => s.open)
  const safe = cats
    .filter((c) => !c.permanent)
    .flatMap((c) => c.items)
    .filter((i) => i.preselected)
    .reduce((s, i) => s + i.sizeBytes, 0)

  return (
    <div className="px-16 pb-32 pt-32">
      <h1 className="text-6xl font-bold tracking-tight text-white">{t('Nettoyage')}</h1>
      <p className="mt-3 max-w-3xl text-xl text-white/60">
        <Rich
          text={t('<b>{size}</b> peuvent être libérés sans risque. Ouvrez une catégorie pour voir chaque fichier avant de valider. Les gros fichiers et la Corbeille ne sont jamais cochés d’office.', { size: formatBytes(safe) })}
        />
      </p>

      {loading && <p className="mt-10 text-lg text-white/50">{t('Analyse des caches, journaux et téléchargements…')}</p>}
      {!loading && cats.length === 0 && <p className="mt-10 text-lg text-white/50">{t('Rien à nettoyer pour l’instant.')}</p>}
      {!loading && !fda && (
        <p className="mt-4 max-w-3xl text-sm text-white/40">
          {t('La Corbeille, le Bureau, les Documents et les sauvegardes iPhone ne sont analysés qu’avec l’accès complet au disque (voir Réglages).')}
        </p>
      )}

      <div className="mt-10 grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-8">
        {cats.map((c) => {
          const Icon = ICONS[c.icon]
          const total = c.items.reduce((s, i) => s + i.sizeBytes, 0)
          return (
            <FocusCard
              key={c.id}
              accent={c.accentColor}
              label={`${c.title}, ${formatBytes(total)}`}
              className="h-[210px] w-full"
              scale={1.05}
              onActivate={() => open({ type: 'cleanup', categoryId: c.id })}
            >
              <div
                className="absolute inset-0"
                style={{ background: `linear-gradient(150deg, ${shade(c.accentColor, -0.35)} 0%, ${shade(c.accentColor, -0.8)} 100%)` }}
              />
              <div className="relative flex h-full flex-col p-7">
                <div className="flex items-start justify-between">
                  <div className="grid size-14 place-items-center rounded-2xl bg-white/15 text-white backdrop-blur">
                    <Icon size={28} />
                  </div>
                  <span className="text-[34px] font-bold tracking-tight text-white">{formatBytes(total)}</span>
                </div>
                <div className="mt-auto">
                  <div className="text-xl font-semibold text-white">{c.title}</div>
                  <div className="mt-1 line-clamp-2 text-sm text-white/60">{c.description}</div>
                </div>
              </div>
            </FocusCard>
          )
        })}
      </div>
    </div>
  )
}
