import { Archive, Boxes, Code2, Container, Copy, Database, Download, FileText, FolderTree, Ghost, Hammer, Package, Smartphone, Trash, type LucideIcon } from 'lucide-react'
import { FocusCard } from '../components/tv/FocusCard'
import { shade } from '../lib/color'
import { safeBytes, totalBytes } from '../lib/cleanup'
import { formatBytes } from '../lib/format'
import { useApp } from '../store/app'
import type { CleanupCategory } from '../types/ui'
import type { CleanupGroup } from '../bindings/CleanupGroup'
import { t } from '../i18n'
import { Rich } from '../i18n/Rich'

const ICONS: Record<CleanupCategory['icon'], LucideIcon> = {
  caches: Database,
  logs: FileText,
  trash: Trash,
  downloads: Download,
  xcode: Hammer,
  large: Archive,
  packages: Package,
  simulator: Smartphone,
  projects: FolderTree,
  docker: Container,
  duplicates: Copy,
  orphans: Ghost,
}

const SECTIONS: { group: CleanupGroup; icon: LucideIcon; title: () => string; text: () => string }[] = [
  { group: 'system', icon: Boxes, title: () => t('Système'), text: () => t('Caches, journaux et installeurs que les apps n’utilisent plus.') },
  { group: 'developer', icon: Code2, title: () => t('Espace développeur'), text: () => t('Tout ce qui est proposé ici se recrée tout seul au prochain build ou à la prochaine installation.') },
  { group: 'files', icon: FolderTree, title: () => t('Vos fichiers'), text: () => t('Gros fichiers, doublons et restes d’apps supprimées : à vérifier avant de valider.') },
]

function CategoryCard({ c }: { c: CleanupCategory }) {
  const open = useApp((s) => s.open)
  const Icon = ICONS[c.icon]
  const total = totalBytes(c)
  return (
    <FocusCard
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
}

export function Cleanup() {
  const cats = useApp((s) => s.cleanup)
  const loading = useApp((s) => s.cleanupLoading)
  const fda = useApp((s) => s.status.fullDiskAccess)
  const safe = safeBytes(cats)

  return (
    <div className="px-16 pb-32 pt-32">
      <h1 className="text-6xl font-bold tracking-tight text-white">{t('Nettoyage')}</h1>
      <p className="mt-3 max-w-3xl text-xl text-white/60">
        <Rich
          text={t('<b>{size}</b> peuvent être libérés sans risque : des fichiers que les apps et les outils recréent. Ouvrez une catégorie pour voir chaque fichier avant de valider.', { size: formatBytes(safe) })}
        />
      </p>

      {loading && <p className="mt-10 text-lg text-white/50">{t('Analyse des caches, des projets et des doublons…')}</p>}
      {!loading && cats.length === 0 && <p className="mt-10 text-lg text-white/50">{t('Rien à nettoyer pour l’instant.')}</p>}
      {!loading && !fda && (
        <p className="mt-4 max-w-3xl text-sm text-white/40">
          {t('La Corbeille, le Bureau, les Documents et les sauvegardes iPhone ne sont analysés qu’avec l’accès complet au disque (voir Réglages).')}
        </p>
      )}

      {SECTIONS.map(({ group, icon: SectionIcon, title, text }) => {
        const list = cats.filter((c) => (c.group ?? 'system') === group)
        if (!list.length) return null
        const size = list.filter((c) => !c.permanent).reduce((s, c) => s + totalBytes(c), 0)
        return (
          <section key={group} className="mt-14">
            <div className="flex items-end justify-between gap-6">
              <div>
                <h2 className="flex items-center gap-3 text-2xl font-bold tracking-tight text-white">
                  <SectionIcon size={22} className="text-white/60" />
                  {title()}
                </h2>
                <p className="mt-1 text-white/50">{text()}</p>
              </div>
              <span className="shrink-0 text-lg font-semibold text-white/60">{formatBytes(size)}</span>
            </div>
            <div className="mt-6 grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-8">
              {list.map((c) => (
                <CategoryCard key={c.id} c={c} />
              ))}
            </div>
          </section>
        )
      })}
    </div>
  )
}
