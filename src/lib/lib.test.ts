import { beforeAll, describe, expect, it } from 'vitest'
import { setLangForTests } from '../i18n'
import { formatBytes, formatRelative } from './format'
import { mockInvoke } from './mock-api'
import type { AppInfo } from '../bindings/AppInfo'
import type { Settings } from '../bindings/Settings'

const nbsp = (s: string) => s.replace(/\s/g, ' ')

beforeAll(() => setLangForTests('fr'))

describe('formatBytes', () => {
  it('affiche les unités du Finder', () => {
    expect(formatBytes(null)).toBe('inconnue')
    expect(formatBytes(512)).toBe('512 o')
    expect(nbsp(formatBytes(1_500_000))).toBe('1,5 Mo')
    expect(nbsp(formatBytes(128_000_000_000))).toBe('128 Go')
  })
})

describe('formatRelative', () => {
  const now = new Date('2026-12-04T12:00:00Z')
  it("n'invente rien quand la date est inconnue", () => {
    expect(formatRelative(null, now)).toBe('inconnue')
  })
  it('produit des durées lisibles', () => {
    expect(formatRelative('2026-12-04T08:00:00Z', now)).toBe("aujourd'hui")
    expect(formatRelative('2026-11-20T12:00:00Z', now)).toBe('il y a 14 jours')
    expect(formatRelative('2024-12-01T12:00:00Z', now)).toBe('il y a 2 ans')
  })
})

describe('mock-api', () => {
  it('fournit les apps fictives', async () => {
    const apps = await mockInvoke<AppInfo[]>('list_apps')
    expect(apps.length).toBeGreaterThanOrEqual(15)
  })
  it('exige la phrase pour désactiver le dry run', async () => {
    await expect(mockInvoke('set_dry_run', { enabled: false })).rejects.toBeTruthy()
    const s = await mockInvoke<Settings>('set_dry_run', { enabled: false, confirmation: 'JE COMPRENDS' })
    expect(s.dryRun).toBe(false)
    const back = await mockInvoke<Settings>('set_dry_run', { enabled: true })
    expect(back.dryRun).toBe(true)
  })
})
