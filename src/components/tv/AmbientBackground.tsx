// Fond en dégradé flou qui prend la couleur de l'élément sélectionné.
// Deux calques en fondu enchaîné : seule l'opacité est animée (60 fps).

import { AnimatePresence, motion } from 'framer-motion'
import { rgba } from '../../lib/color'
import { useApp } from '../../store/app'

export function AmbientBackground() {
  const accent = useApp((s) => s.accent)
  return (
    <div aria-hidden className="pointer-events-none fixed inset-0 -z-10 overflow-hidden bg-[#08080c]">
      <AnimatePresence initial={false}>
        <motion.div
          key={accent}
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.9, ease: 'easeInOut' }}
          className="absolute inset-0"
          style={{
            background: [
              `radial-gradient(70% 60% at 15% 0%, ${rgba(accent, 0.55)} 0%, transparent 70%)`,
              `radial-gradient(60% 55% at 85% 15%, ${rgba(accent, 0.3)} 0%, transparent 70%)`,
              `radial-gradient(80% 60% at 50% 110%, ${rgba(accent, 0.18)} 0%, transparent 70%)`,
            ].join(', '),
          }}
        />
      </AnimatePresence>
      {/* Voile pour garder le texte lisible quelle que soit la couleur. */}
      <div className="absolute inset-0 bg-gradient-to-b from-black/10 via-black/30 to-black/60" />
    </div>
  )
}
