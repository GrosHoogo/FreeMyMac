// Traduction façon gettext : le texte français sert de clé, `en.ts` donne l'anglais.
// L'anglais est la langue par défaut. Changer de langue recharge l'interface :
// `t()` peut donc être appelé partout, y compris dans des constantes de module.

import en from './en'

export type Lang = 'en' | 'fr'

const KEY = 'freemymac.lang'

function readLang(): Lang {
  try {
    return localStorage.getItem(KEY) === 'fr' ? 'fr' : 'en'
  } catch {
    return 'en'
  }
}

let current: Lang = readLang()

export const lang = () => current

/** Pour les tests : change la langue sans recharger. */
export function setLangForTests(l: Lang) {
  current = l
}

/** Enregistre la langue puis recharge l'interface. */
export function saveLang(l: Lang) {
  localStorage.setItem(KEY, l)
  current = l
}

/** Locale pour Intl (nombres, dates). */
export const locale = () => (current === 'fr' ? 'fr-FR' : 'en-US')

const DICT: Record<string, string> = en

/** Traduit `fr` et remplace les `{nom}` par `vars`. */
export function t(fr: string, vars?: Record<string, string | number>): string {
  let s = current === 'fr' ? fr : (DICT[fr] ?? fr)
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v))
  return s
}

/** Singulier ou pluriel selon `n` (règle française : 0 et 1 au singulier ; anglais : 1 seul). */
export function plural(n: number, one: string, many: string, vars?: Record<string, string | number>): string {
  const single = current === 'fr' ? n <= 1 : n === 1
  return t(single ? one : many, { n: n.toLocaleString(locale()), ...vars })
}
