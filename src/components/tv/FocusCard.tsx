// Carte « tvOS » : au focus (clavier ou survol), elle grossit, s'incline
// en parallaxe selon la souris, projette une ombre profonde et reçoit un reflet.
// Seuls transform et opacity sont animés.

import { motion, useMotionTemplate, useMotionValue, useSpring, useTransform } from 'framer-motion'
import { useRef, useState, type ReactNode } from 'react'
import { useApp } from '../../store/app'

type Props = {
  accent?: string | null
  label: string
  className?: string
  children: ReactNode
  /** Contenu sous la carte (titre, métadonnées), comme sur tvOS. */
  below?: ReactNode
  onActivate?: () => void
  /** Barre d'espace : sélection multiple. */
  onToggle?: () => void
  scale?: number
}

export function FocusCard({ accent, label, className = '', children, below, onActivate, onToggle, scale = 1.08 }: Props) {
  const ref = useRef<HTMLButtonElement>(null)
  const [active, setActive] = useState(false)
  const setAccent = useApp((s) => s.setAccent)

  const mx = useMotionValue(0)
  const my = useMotionValue(0)
  const spring = { stiffness: 220, damping: 22, mass: 0.6 }
  const rotateX = useSpring(useTransform(my, [-0.5, 0.5], [7, -7]), spring)
  const rotateY = useSpring(useTransform(mx, [-0.5, 0.5], [-9, 9]), spring)
  const gx = useTransform(mx, [-0.5, 0.5], ['10%', '90%'])
  const gy = useTransform(my, [-0.5, 0.5], ['0%', '100%'])
  const glare = useMotionTemplate`radial-gradient(circle at ${gx} ${gy}, rgba(255,255,255,0.32), rgba(255,255,255,0) 55%)`

  const resetTilt = () => {
    mx.set(0)
    my.set(0)
  }

  return (
    <div className="group/card relative shrink-0" style={{ perspective: 1100 }}>
      <motion.div
        animate={{ scale: active ? scale : 1, y: active ? -6 : 0 }}
        transition={{ type: 'spring', stiffness: 320, damping: 24 }}
        className="relative"
        style={{ zIndex: active ? 10 : 1 }}
      >
        {/* Ombre profonde : calque séparé dont seule l'opacité change. */}
        <motion.div
          aria-hidden
          animate={{ opacity: active ? 1 : 0 }}
          transition={{ duration: 0.25 }}
          className="absolute inset-0 rounded-[28px] shadow-[0_40px_70px_-18px_rgba(0,0,0,0.85)]"
        />
        <motion.button
          ref={ref}
          type="button"
          data-focusable
          aria-label={label}
          onMouseEnter={() => ref.current?.focus({ preventScroll: true })}
          onMouseMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect()
            mx.set((e.clientX - r.left) / r.width - 0.5)
            my.set((e.clientY - r.top) / r.height - 0.5)
          }}
          onMouseLeave={resetTilt}
          onFocus={() => {
            setActive(true)
            if (accent) setAccent(accent)
          }}
          onBlur={() => {
            setActive(false)
            resetTilt()
          }}
          onClick={onActivate}
          onKeyDown={(e) => {
            if (e.key === ' ' && onToggle) {
              e.preventDefault()
              onToggle()
            }
          }}
          style={{ rotateX, rotateY, transformStyle: 'preserve-3d' }}
          className={`relative block scroll-mb-28 scroll-mt-36 overflow-hidden rounded-[28px] text-left outline-none ring-1 ring-white/10 focus-visible:ring-2 focus-visible:ring-white/80 ${className}`}
        >
          {children}
          <motion.div
            aria-hidden
            className="pointer-events-none absolute inset-0"
            style={{ background: glare }}
            animate={{ opacity: active ? 1 : 0 }}
            transition={{ duration: 0.2 }}
          />
        </motion.button>
      </motion.div>
      {below && (
        <motion.div animate={{ opacity: active ? 1 : 0.7, y: active ? 10 : 0 }} transition={{ duration: 0.2 }}>
          {below}
        </motion.div>
      )}
    </div>
  )
}
