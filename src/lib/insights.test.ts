import { describe, expect, it } from 'vitest'
import { setLangForTests } from '../i18n'
import type { AppInfo } from '../bindings/AppInfo'
import apps from '../mocks/apps.json'
import { defaultQuery, filterApps, rows, suggestions } from './insights'

const all = apps as AppInfo[]
const now = new Date('2026-12-04T12:00:00Z')
const byId = (id: string) => all.find((a) => a.id === id)!

// Avant la collecte : certains `describe` calculent leurs données tout de suite.
setLangForTests('fr')

const base: AppInfo = {
  id: 'x', name: 'X', bundleId: 'com.x', publisher: null, version: null, path: '/Applications/X.app',
  sizeBytes: 2e9, sizeIsEstimate: false, installedAt: '2020-01-01T00:00:00Z', lastUsedAt: null, lastUsedSource: null,
  source: 'manual', category: 'other', icon: null, accentColor: null, protection: null,
}

describe('suggestions', () => {
  const s = suggestions(all, now)
  const ids = s.map((x) => x.app.id)

  it('ne propose jamais une app protégée', () => {
    expect(ids).not.toContain('safari')
    expect(ids).not.toContain('malwarebytes')
  })

  it('propose les grosses apps inutilisées avec une raison lisible', () => {
    const bg3 = s.find((x) => x.app.id === 'bg3')!
    expect(bg3).toBeDefined()
    expect(bg3.reasons[0]).toMatch(/^Pas lancé depuis/)
    expect(bg3.reasons.join(' ')).toMatch(/137 Go/)
  })

  it('ne propose pas les apps utilisées récemment', () => {
    expect(ids).not.toContain('vscode')
    expect(ids).not.toContain('figma')
  })

  it("explique l'absence d'ouverture sans inventer de date", () => {
    const teams = s.find((x) => x.app.id === 'teams')!
    expect(teams.reasons[0]).toMatch(/Aucune ouverture enregistrée/)
  })

  it("ignore une app sans date d'installation ni d'utilisation", () => {
    const r = suggestions([{ ...base, installedAt: null }], now)
    expect(r).toHaveLength(0)
  })

  it("sans accès complet au disque, une app App Store sans date n'est pas suggérée", () => {
    const store = { ...base, source: 'appStore' as const }
    expect(suggestions([store], now, false)).toHaveLength(0)
    expect(rows([store], now, false).neverUsed).toHaveLength(0)
    // Avec l'accès, l'absence de date redevient significative.
    expect(suggestions([store], now, true)).toHaveLength(1)
    // Les apps hors App Store restent lisibles sans l'accès.
    expect(suggestions([base], now, false)).toHaveLength(1)
  })

  it('classe les plus pertinentes en premier', () => {
    expect(s[0].score).toBeGreaterThanOrEqual(s[s.length - 1].score)
  })
})

describe('rows', () => {
  const r = rows(all, now)
  it('trie les plus lourdes par taille', () => {
    expect(r.heaviest[0].id).toBe('bg3')
  })
  it('ne met dans « jamais utilisées » que des apps sans ouverture enregistrée', () => {
    expect(r.neverUsed.every((a) => a.lastUsedAt === null)).toBe(true)
  })
  it('regroupe les jeux', () => {
    expect(r.games.map((g) => g.id).sort()).toEqual(['bg3', 'cities', 'hades'])
  })
})

describe('filterApps', () => {
  it('cherche sans tenir compte des accents ni de la casse', () => {
    const r = filterApps(all, { ...defaultQuery, search: 'MICROSOFT' }, now)
    expect(r.map((a) => a.id).sort()).toEqual(['teams', 'vscode', 'word'])
  })
  it('filtre par taille et ancienneté', () => {
    const r = filterApps(all, { ...defaultQuery, size: 'over10g', age: 'unused6m' }, now)
    expect(r.map((a) => a.id)).toEqual(['bg3'])
  })
  it('met les dates inconnues en fin de tri', () => {
    const r = filterApps(all, { ...defaultQuery, sort: 'lastUsed' }, now)
    expect(r[r.length - 1].lastUsedAt).toBeNull()
  })
  it(byId('xcode').name + ' est trouvé par son identifiant', () => {
    expect(filterApps(all, { ...defaultQuery, search: 'dt.xcode' }, now)[0].id).toBe('xcode')
  })
})
