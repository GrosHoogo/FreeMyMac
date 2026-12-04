// Analyse de l'inventaire : rangées du tableau de bord et suggestions
// « probablement inutiles », chacune avec sa raison affichée.
// Règle d'or : une date inconnue n'est jamais traitée comme une date ancienne.

import type { AppInfo } from '../bindings/AppInfo'
import { formatBytes, formatRelative } from './format'
import { lang, t } from '../i18n'

const DAY = 86_400_000

/**
 * Sans accès complet au disque, macOS cache les conteneurs des apps App Store :
 * leur absence de date ne prouve rien, elle ne doit donc rien suggérer.
 */
export function unknownUsageIsMeaningful(app: AppInfo, fullDiskAccess: boolean): boolean {
  return app.lastUsedAt == null && (fullDiskAccess || app.source !== 'appStore')
}
export const GB = 1e9

export function daysSince(iso: string | null, now: Date): number | null {
  return iso ? Math.floor((now.getTime() - new Date(iso).getTime()) / DAY) : null
}

export type Suggestion = {
  app: AppInfo
  reasons: string[]
  /** Plus le score est haut, plus la suggestion est pertinente. */
  score: number
}

/**
 * Une app est suggérée si elle n'est pas protégée ET :
 * - n'a pas été ouverte depuis plus de 6 mois et pèse au moins 300 Mo ;
 * - ou n'a aucune ouverture enregistrée et a été installée il y a plus de 90 jours.
 */
export function suggestions(apps: AppInfo[], now = new Date(), fullDiskAccess = true): Suggestion[] {
  const out: Suggestion[] = []
  for (const app of apps) {
    if (app.protection) continue
    const size = app.sizeBytes ?? 0
    const unused = daysSince(app.lastUsedAt, now)
    const installed = daysSince(app.installedAt, now)
    const reasons: string[] = []
    let score = 0

    if (unused != null && unused > 180 && size >= 300e6) {
      const rel = formatRelative(app.lastUsedAt, now)
      const d = lang() === 'fr' ? rel.replace('il y a ', '') : rel
      reasons.push(app.category === 'games' ? t('Pas lancé depuis {d}', { d }) : t('Pas ouverte depuis {d}', { d }))
      score += unused / 30
    } else if (unknownUsageIsMeaningful(app, fullDiskAccess) && installed != null && installed > 90) {
      reasons.push(t('Aucune ouverture enregistrée depuis son installation, {when}', { when: formatRelative(app.installedAt, now) }))
      score += installed / 45
    }
    if (reasons.length === 0) continue

    if (size >= GB) reasons.push(t('Occupe {size}', { size: formatBytes(size) }))
    score *= 1 + Math.log10(1 + size / 100e6)
    out.push({ app, reasons, score })
  }
  return out.sort((a, b) => b.score - a.score)
}

export type Rows = {
  heaviest: AppInfo[]
  neverUsed: AppInfo[]
  games: AppInfo[]
  recent: AppInfo[]
}

export function rows(apps: AppInfo[], now = new Date(), fullDiskAccess = true): Rows {
  const bySize = (a: AppInfo, b: AppInfo) => (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0)
  return {
    heaviest: [...apps].sort(bySize).slice(0, 12),
    neverUsed: apps
      .filter((a) => unknownUsageIsMeaningful(a, fullDiskAccess) && (daysSince(a.installedAt, now) ?? 0) > 30)
      .sort(bySize),
    games: apps.filter((a) => a.category === 'games').sort(bySize),
    recent: apps
      .filter((a) => (daysSince(a.installedAt, now) ?? Infinity) <= 365)
      .sort((a, b) => (b.installedAt ?? '').localeCompare(a.installedAt ?? '')),
  }
}

export type SortKey = 'size' | 'name' | 'lastUsed' | 'installed'
export type AgeFilter = 'all' | 'unused6m' | 'unused1y' | 'unknown'
export type SizeFilter = 'all' | 'over1g' | 'over10g'

export type AppQuery = {
  search: string
  sort: SortKey
  category: AppInfo['category'] | 'all'
  size: SizeFilter
  age: AgeFilter
}

export const defaultQuery: AppQuery = { search: '', sort: 'size', category: 'all', size: 'all', age: 'all' }

const normalize = (s: string) =>
  s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()

export function filterApps(apps: AppInfo[], q: AppQuery, now = new Date()): AppInfo[] {
  const needle = normalize(q.search.trim())
  const list = apps.filter((a) => {
    if (needle && !normalize(`${a.name} ${a.publisher ?? ''} ${a.bundleId ?? ''}`).includes(needle)) return false
    if (q.category !== 'all' && a.category !== q.category) return false
    const size = a.sizeBytes ?? 0
    if (q.size === 'over1g' && size < GB) return false
    if (q.size === 'over10g' && size < 10 * GB) return false
    const unused = daysSince(a.lastUsedAt, now)
    if (q.age === 'unused6m' && !(unused != null && unused > 180)) return false
    if (q.age === 'unused1y' && !(unused != null && unused > 365)) return false
    if (q.age === 'unknown' && a.lastUsedAt != null) return false
    return true
  })
  const cmp: Record<SortKey, (a: AppInfo, b: AppInfo) => number> = {
    size: (a, b) => (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0),
    name: (a, b) => a.name.localeCompare(b.name, 'fr'),
    // Dates inconnues toujours en fin de liste.
    lastUsed: (a, b) => (a.lastUsedAt ?? '9999').localeCompare(b.lastUsedAt ?? '9999'),
    installed: (a, b) => (b.installedAt ?? '').localeCompare(a.installedAt ?? ''),
  }
  return list.sort(cmp[q.sort])
}
