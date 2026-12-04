// Icône d'app. Utilise la vraie icône si disponible, sinon un monogramme
// sur la couleur dominante (cas des données fictives).

import type { AppInfo } from '../../bindings/AppInfo'
import { useState } from 'react'
import { iconUrl } from '../../lib/api'
import { isLight, shade } from '../../lib/color'

function initials(name: string): string {
  const words = name
    .replace(/['’]/g, '')
    .replace(/[^\p{L}\p{N} ]/gu, ' ')
    .split(/\s+/)
    .filter(Boolean)
  if (words.length === 1) return words[0].slice(0, 2)
  return (words[0][0] + words[1][0]).toUpperCase()
}

export function AppIcon({ app, size = 72 }: { app: Pick<AppInfo, 'name' | 'icon' | 'accentColor'>; size?: number }) {
  const accent = app.accentColor ?? '#64748B'
  const radius = size * 0.225 // proportions des icônes macOS
  const [broken, setBroken] = useState(false)
  if (app.icon && !broken) {
    // Les vraies icônes macOS ont déjà leur forme et leur transparence : on ne les rogne pas.
    return (
      <img
        src={iconUrl(app.icon)}
        alt=""
        width={size}
        height={size}
        className="shrink-0 object-contain drop-shadow-[0_6px_14px_rgba(0,0,0,0.45)]"
        draggable={false}
        onError={() => setBroken(true)}
      />
    )
  }
  return (
    <div
      aria-hidden
      className="relative grid shrink-0 place-items-center overflow-hidden font-semibold tracking-tight"
      style={{
        width: size,
        height: size,
        borderRadius: radius,
        fontSize: size * 0.36,
        color: isLight(accent) ? '#111' : '#fff',
        background: `linear-gradient(160deg, ${shade(accent, 0.18)} 0%, ${accent} 45%, ${shade(accent, -0.35)} 100%)`,
        boxShadow: `inset 0 1px 0 rgba(255,255,255,.35), 0 ${size * 0.08}px ${size * 0.2}px rgba(0,0,0,.35)`,
      }}
    >
      {initials(app.name)}
      <div className="absolute inset-x-0 top-0 h-1/2 bg-gradient-to-b from-white/25 to-transparent" />
    </div>
  )
}
