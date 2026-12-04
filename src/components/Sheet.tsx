// Panneau modal en verre. Capture la navigation clavier (data-nav-root),
// donne le focus au premier élément et le rend à la fermeture.

import { motion } from 'framer-motion'
import { X } from 'lucide-react'
import { useEffect, useRef, type ReactNode } from 'react'
import { t } from '../i18n'

type Props = {
  title: string
  subtitle?: ReactNode
  onClose: () => void
  children: ReactNode
  footer?: ReactNode
  width?: string
}

export function Sheet({ title, subtitle, onClose, children, footer, width = 'max-w-3xl' }: Props) {
  const ref = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null
    const first = ref.current?.querySelector<HTMLElement>('[data-autofocus], [data-focusable]')
    first?.focus({ preventScroll: true })
    return () => previous?.focus({ preventScroll: true })
  }, [])

  // Échap ferme d'abord le panneau (capture : avant la navigation globale).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      e.stopImmediatePropagation()
      onClose()
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [onClose])

  return (
    <motion.div
      className="fixed inset-0 z-50 flex items-center justify-center p-10"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.2 }}
    >
      <div className="absolute inset-0 bg-black/55 backdrop-blur-md" onClick={onClose} />
      <motion.div
        ref={ref}
        data-nav-root
        role="dialog"
        aria-modal="true"
        aria-label={title}
        initial={{ y: 40, scale: 0.96, opacity: 0 }}
        animate={{ y: 0, scale: 1, opacity: 1 }}
        exit={{ y: 30, scale: 0.97, opacity: 0 }}
        transition={{ type: 'spring', stiffness: 260, damping: 26 }}
        className={`relative flex max-h-full w-full ${width} flex-col overflow-hidden rounded-[32px] border border-white/10 bg-[#0c1424]/90 shadow-[0_50px_100px_-20px_rgba(0,0,0,0.9)] backdrop-blur-2xl`}
      >
        <div className="flex items-start justify-between gap-6 px-9 pb-4 pt-8">
          <div className="min-w-0">
            <h2 className="text-3xl font-bold tracking-tight text-white">{title}</h2>
            {subtitle && <div className="mt-1.5 text-[15px] text-white/55">{subtitle}</div>}
          </div>
          <button
            type="button"
            aria-label={t('Fermer')}
            onClick={onClose}
            className="grid size-10 shrink-0 place-items-center rounded-full bg-white/10 text-white/70 outline-none hover:bg-white/20 focus-visible:ring-4 focus-visible:ring-white/40"
          >
            <X size={20} />
          </button>
        </div>
        <div className="no-scrollbar min-h-0 flex-1 overflow-y-auto px-9 pb-6">{children}</div>
        {footer && <div className="flex items-center gap-3 border-t border-white/10 bg-black/20 px-9 py-5">{footer}</div>}
      </motion.div>
    </motion.div>
  )
}
