import { RefreshCw, Search } from 'lucide-react'
import { useMemo, useState } from 'react'
import { AppCard } from '../components/tv/AppCard'
import { Button } from '../components/ui'
import { formatBytes, formatRelative } from '../lib/format'
import { CATEGORY_LABEL } from '../lib/labels'
import { defaultQuery, filterApps, type AgeFilter, type AppQuery, type SizeFilter, type SortKey } from '../lib/insights'
import { useApp } from '../store/app'
import { t } from '../i18n'


const SORTS: { id: SortKey; label: string }[] = [
  { id: 'size', label: t('Taille') },
  { id: 'name', label: t('Nom') },
  { id: 'lastUsed', label: t('Moins utilisées') },
  { id: 'installed', label: t('Récentes') },
]
const SIZES: { id: SizeFilter; label: string }[] = [
  { id: 'all', label: t('Toutes tailles') },
  { id: 'over1g', label: t('> 1 Go') },
  { id: 'over10g', label: t('> 10 Go') },
]
const AGES: { id: AgeFilter; label: string }[] = [
  { id: 'all', label: t('Toutes') },
  { id: 'unused6m', label: t('Inutilisées 6 mois') },
  { id: 'unused1y', label: t('Inutilisées 1 an') },
  { id: 'unknown', label: t('Utilisation inconnue') },
]

function Chip({ on, onClick, children }: { on: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      data-focusable
      aria-pressed={on}
      onClick={onClick}
      className={`rounded-full px-4 py-1.5 text-sm font-semibold outline-none transition-[transform,background-color] focus-visible:scale-110 focus-visible:ring-2 focus-visible:ring-white/60 ${
        on ? 'bg-white text-black' : 'bg-white/[0.08] text-white/70 hover:bg-white/15'
      }`}
    >
      {children}
    </button>
  )
}

export function Apps() {
  const apps = useApp((s) => s.apps)
  const [q, setQ] = useState<AppQuery>(defaultQuery)
  const list = useMemo(() => filterApps(apps, q), [apps, q])
  const total = list.reduce((s, a) => s + (a.sizeBytes ?? 0), 0)
  const set = (patch: Partial<AppQuery>) => setQ((p) => ({ ...p, ...patch }))
  const categories = [...new Set(apps.map((a) => a.category))]

  return (
    <div className="px-16 pb-32 pt-32">
      <div className="flex items-end justify-between gap-8">
        <div>
          <h1 className="text-6xl font-bold tracking-tight text-white">{t('Applications')}</h1>
          <p className="mt-2 text-lg text-white/55">
            {t('{shown} sur {all}', { shown: list.length, all: apps.length })} · {formatBytes(total)}
          </p>
        </div>
        <div className="flex items-center gap-3">
        <Button variant="ghost" icon={<RefreshCw size={16} />} onClick={() => useApp.getState().load(true)}>
          {t('Réanalyser')}
        </Button>
        <label className="flex h-12 w-[380px] items-center gap-3 rounded-2xl border border-white/10 bg-white/[0.08] px-4 backdrop-blur-xl focus-within:ring-2 focus-within:ring-white/60">
          <Search size={18} className="text-white/50" />
          <input
            data-focusable
            value={q.search}
            onChange={(e) => set({ search: e.target.value })}
            placeholder={t('Nom, éditeur ou identifiant')}
            aria-label={t('Rechercher une application')}
            className="w-full bg-transparent text-[16px] text-white outline-none placeholder:text-white/35"
          />
        </label>
        </div>
      </div>

      <div className="mt-8 flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="w-20 text-sm text-white/40">{t('Trier')}</span>
          {SORTS.map((s) => (
            <Chip key={s.id} on={q.sort === s.id} onClick={() => set({ sort: s.id })}>{s.label}</Chip>
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="w-20 text-sm text-white/40">{t('Catégorie')}</span>
          <Chip on={q.category === 'all'} onClick={() => set({ category: 'all' })}>{t('Toutes')}</Chip>
          {categories.map((c) => (
            <Chip key={c} on={q.category === c} onClick={() => set({ category: c })}>{CATEGORY_LABEL[c]}</Chip>
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="w-20 text-sm text-white/40">{t('Filtres')}</span>
          {SIZES.map((s) => (
            <Chip key={s.id} on={q.size === s.id} onClick={() => set({ size: s.id })}>{s.label}</Chip>
          ))}
          <span className="mx-2 h-5 w-px bg-white/15" />
          {AGES.map((s) => (
            <Chip key={s.id} on={q.age === s.id} onClick={() => set({ age: s.id })}>{s.label}</Chip>
          ))}
        </div>
      </div>

      <p className="mt-6 text-sm text-white/35">{t('Espace : sélectionner · Entrée : détails · flèches : se déplacer')}</p>

      {list.length === 0 ? (
        <p className="mt-16 text-center text-xl text-white/40">{t('Aucune application ne correspond.')}</p>
      ) : (
        <div className="mt-6 grid grid-cols-[repeat(auto-fill,240px)] justify-between gap-x-5 gap-y-6">
          {list.map((a) => (
            <AppCard
              key={a.id}
              app={a}
              size="md"
              meta={a.lastUsedAt ? t('Ouverte {when}', { when: formatRelative(a.lastUsedAt) }) : t('Dernière utilisation : inconnue')}
            />
          ))}
        </div>
      )}
    </div>
  )
}
