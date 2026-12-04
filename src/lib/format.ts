// Formatage à la française (Go, dates relatives). Base 1000 comme le Finder.

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null) return 'inconnue'
  if (bytes < 1000) return `${bytes} o`
  const units = ['Ko', 'Mo', 'Go', 'To']
  let v = bytes
  let i = -1
  do {
    v /= 1000
    i++
  } while (v >= 1000 && i < units.length - 1)
  const digits = v >= 100 ? 0 : 1
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: digits })} ${units[i]}`
}

export function formatRelative(iso: string | null | undefined, now = new Date()): string {
  if (!iso) return 'inconnue'
  const days = Math.floor((now.getTime() - new Date(iso).getTime()) / 86_400_000)
  if (days <= 0) return "aujourd'hui"
  if (days === 1) return 'hier'
  if (days < 30) return `il y a ${days} jours`
  const months = Math.floor(days / 30.44)
  if (months < 12) return `il y a ${months} mois`
  const years = Math.floor(days / 365.25)
  return years === 1 ? 'il y a 1 an' : `il y a ${years} ans`
}
