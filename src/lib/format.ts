// Formats selon la langue (octets base 1000 comme le Finder, dates relatives).

import { lang, locale, t } from '../i18n'

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null) return t('inconnue')
  const fr = lang() === 'fr'
  if (bytes < 1000) return `${bytes} ${fr ? 'o' : 'B'}`
  const units = fr ? ['Ko', 'Mo', 'Go', 'To'] : ['KB', 'MB', 'GB', 'TB']
  let v = bytes
  let i = -1
  do {
    v /= 1000
    i++
  } while (v >= 1000 && i < units.length - 1)
  const digits = v >= 100 ? 0 : 1
  return `${v.toLocaleString(locale(), { maximumFractionDigits: digits })} ${units[i]}`
}

export function formatRelative(iso: string | null | undefined, now = new Date()): string {
  if (!iso) return t('inconnue')
  const days = Math.floor((now.getTime() - new Date(iso).getTime()) / 86_400_000)
  if (days <= 0) return t("aujourd'hui")
  if (days === 1) return t('hier')
  if (days < 30) return t('il y a {n} jours', { n: days })
  const months = Math.floor(days / 30.44)
  if (months < 12) return months === 1 ? t('il y a 1 mois') : t('il y a {n} mois', { n: months })
  const years = Math.floor(days / 365.25)
  return years === 1 ? t('il y a 1 an') : t('il y a {n} ans', { n: years })
}
