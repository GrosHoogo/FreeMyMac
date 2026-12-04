import { afterAll, describe, expect, it } from 'vitest'
import en from './en'
import { plural, setLangForTests, t } from '.'

// Tout le code de l'interface, sous forme de texte (hors tests et types générés).
const sources = import.meta.glob(['../**/*.{ts,tsx}', '!../**/*.test.{ts,tsx}', '!../bindings/**'], {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>

/** Littéraux passés à t('…') ou plural(n, '…', '…'). */
function literals(src: string): string[] {
  const out: string[] = []
  const str = String.raw`('(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*")`
  const unquote = (q: string) => q.slice(1, -1).replace(/\\'/g, "'").replace(/\\"/g, '"')
  for (const m of src.matchAll(new RegExp(String.raw`\bt\(\s*` + str, 'g'))) out.push(unquote(m[1]))
  for (const m of src.matchAll(new RegExp(String.raw`\bplural\([^,]+,\s*` + str + String.raw`\s*,\s*` + str, 'g'))) {
    out.push(unquote(m[1]), unquote(m[2]))
  }
  return out
}

describe('i18n', () => {
  afterAll(() => setLangForTests('en'))

  it('chaque texte de l’interface a sa traduction anglaise', () => {
    const missing = new Set<string>()
    expect(Object.keys(sources).length).toBeGreaterThan(30)
    for (const [f, src] of Object.entries(sources)) {
      for (const s of literals(src)) if (!(s in en)) missing.add(`${f} → ${s}`)
    }
    expect([...missing]).toEqual([])
  })

  it('garde les mêmes {variables} en anglais', () => {
    const vars = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort()
    const bad = Object.entries(en).filter(([fr, e]) => vars(fr).join() !== vars(e).join())
    expect(bad).toEqual([])
  })

  it('traduit, interpole et accorde', () => {
    setLangForTests('en')
    expect(t('il y a {n} jours', { n: 3 })).toBe('3 days ago')
    expect(t('texte absent du dictionnaire')).toBe('texte absent du dictionnaire')
    setLangForTests('fr')
    expect(t('il y a {n} jours', { n: 3 })).toBe('il y a 3 jours')
    expect(plural(0, 'il y a {n} jours', 'il y a {n} jours')).toBe('il y a 0 jours')
    setLangForTests('en')
    expect(plural(2, 'il y a 1 an', 'il y a {n} ans')).toBe('2 years ago')
  })
})
