// Fond en dégradé flou aux couleurs du logo.

import { BRAND_GLOW, BRAND_NIGHT } from '../../lib/brand'
import { rgba } from '../../lib/color'

const GLOW = [
  `radial-gradient(70% 60% at 15% 0%, ${rgba(BRAND_GLOW, 0.5)} 0%, transparent 70%)`,
  `radial-gradient(60% 55% at 85% 15%, ${rgba('#38BDF8', 0.22)} 0%, transparent 70%)`,
  `radial-gradient(80% 60% at 50% 110%, ${rgba(BRAND_GLOW, 0.18)} 0%, transparent 70%)`,
].join(', ')

export function AmbientBackground() {
  return (
    <div aria-hidden className="pointer-events-none fixed inset-0 -z-10 overflow-hidden" style={{ background: BRAND_NIGHT }}>
      <div className="absolute inset-0" style={{ background: GLOW }} />
      {/* Voile pour garder le texte lisible. */}
      <div className="absolute inset-0 bg-gradient-to-b from-black/10 via-black/30 to-black/60" />
    </div>
  )
}
