// Petits composants partagés : boutons, cases, interrupteurs, badge simulation.

import { Check, FlaskConical, ShieldAlert } from 'lucide-react'
import { AnimatePresence, motion } from 'framer-motion'
import { X } from 'lucide-react'
import type { ButtonHTMLAttributes, ReactNode } from 'react'
import { useApp } from '../store/app'
import { t } from '../i18n'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'glass' | 'danger' | 'ghost'
  size?: 'md' | 'lg'
  icon?: ReactNode
  /** Bords entièrement arrondis (barres flottantes). */
  pill?: boolean
}

export function Button({ variant = 'glass', size = 'md', icon, pill = false, className = '', children, ...rest }: ButtonProps) {
  const styles = {
    primary: 'bg-white text-black hover:bg-white focus-visible:ring-white/60',
    glass: 'bg-white/10 text-white hover:bg-white/20 border border-white/10 backdrop-blur-xl focus-visible:bg-white/25',
    danger: 'bg-red-500 text-white hover:bg-red-400 focus-visible:ring-red-300/60',
    ghost: 'text-white/70 hover:text-white hover:bg-white/10',
  }[variant]
  const radius = pill ? 'rounded-full' : size === 'lg' ? 'rounded-2xl' : 'rounded-xl'
  const sizes = `${size === 'lg' ? 'h-14 px-8 text-lg' : 'h-11 px-5 text-[15px]'} ${radius}`
  return (
    <button
      type="button"
      data-focusable
      className={`inline-flex items-center justify-center gap-2 font-semibold outline-none transition-[transform,background-color] duration-200 focus-visible:scale-[1.04] focus-visible:ring-4 active:scale-[0.98] disabled:pointer-events-none disabled:opacity-40 ${sizes} ${styles} ${className}`}
      {...rest}
    >
      {icon}
      {children}
    </button>
  )
}

export function Checkbox({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={checked}
      aria-label={label}
      data-focusable
      onClick={() => onChange(!checked)}
      className={`grid size-6 shrink-0 place-items-center rounded-md border outline-none transition-colors focus-visible:ring-4 focus-visible:ring-white/40 ${
        checked ? 'border-white bg-white text-black' : 'border-white/30 bg-white/5'
      }`}
    >
      {checked && <Check size={15} strokeWidth={3} />}
    </button>
  )
}

export function Toggle({ on, onChange, label, disabled }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      data-focusable
      onClick={() => onChange(!on)}
      className={`relative h-8 w-14 shrink-0 rounded-full outline-none transition-colors focus-visible:ring-4 focus-visible:ring-white/40 disabled:opacity-40 ${
        on ? 'bg-emerald-400' : 'bg-white/20'
      }`}
    >
      <motion.span
        layout
        transition={{ type: 'spring', stiffness: 500, damping: 32 }}
        className={`absolute top-1 size-6 rounded-full bg-white shadow ${on ? 'right-1' : 'left-1'}`}
      />
    </button>
  )
}

export function DryRunBadge() {
  const dryRun = useApp((s) => s.settings.dryRun)
  return dryRun ? (
    <span className="flex items-center gap-1.5 rounded-full bg-emerald-400/15 px-3 py-1.5 text-[13px] font-semibold text-emerald-300">
      <FlaskConical size={14} /> Simulation
    </span>
  ) : (
    <span className="flex items-center gap-1.5 rounded-full bg-red-400/20 px-3 py-1.5 text-[13px] font-semibold text-red-300">
      <ShieldAlert size={14} /> {t('Actions réelles')}
    </span>
  )
}

export function Pill({ children, tone = 'neutral' }: { children: ReactNode; tone?: 'neutral' | 'warn' | 'good' | 'bad' }) {
  const t = {
    neutral: 'bg-white/10 text-white/70',
    warn: 'bg-amber-400/15 text-amber-300',
    good: 'bg-emerald-400/15 text-emerald-300',
    bad: 'bg-red-400/15 text-red-300',
  }[tone]
  return <span className={`rounded-full px-2.5 py-0.5 text-xs font-semibold ${t}`}>{children}</span>
}

/** Barre flottante en bas de l'écran pour agir sur une sélection. */
export function SelectionBar({
  open,
  summary,
  onClear,
  action,
}: {
  open: boolean
  summary: ReactNode
  onClear: () => void
  action: { label: string; icon: ReactNode; onClick: () => void }
}) {
  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ y: 120, opacity: 0 }}
          animate={{ y: 0, opacity: 1 }}
          exit={{ y: 120, opacity: 0 }}
          transition={{ type: 'spring', stiffness: 300, damping: 30 }}
          className="pointer-events-none fixed inset-x-0 bottom-8 z-40 flex justify-center"
        >
          <div className="pointer-events-auto flex items-center gap-2 rounded-full border border-white/10 bg-[#1b1b23]/85 p-2 pl-6 shadow-[0_30px_60px_-15px_rgba(0,0,0,0.9)] backdrop-blur-2xl">
            <span className="mr-2 whitespace-nowrap text-[16px] tabular-nums text-white/80">{summary}</span>
            <button
              type="button"
              data-focusable
              onClick={onClear}
              title={t('Tout désélectionner')}
              aria-label={t('Tout désélectionner')}
              className="grid size-11 shrink-0 place-items-center rounded-full text-white/60 outline-none transition-colors hover:bg-white/10 hover:text-white focus-visible:ring-4 focus-visible:ring-white/40"
            >
              <X size={18} />
            </button>
            <Button variant="primary" pill icon={action.icon} onClick={action.onClick}>
              {action.label}
            </Button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}
