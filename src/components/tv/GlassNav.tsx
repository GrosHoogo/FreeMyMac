// Barre de navigation flottante en verre dépoli, façon tvOS.

import { motion } from 'framer-motion'
import { TABS } from '../../lib/labels'
import { useApp } from '../../store/app'
import { DryRunBadge } from '../ui'
import { t } from '../../i18n'


export function GlassNav() {
  const screen = useApp((s) => s.screen)
  const go = useApp((s) => s.go)
  return (
    <header data-tauri-drag-region className="fixed inset-x-0 top-0 z-30 flex h-24 items-center justify-center">
      {/* À gauche : espace pour les boutons de fenêtre macOS. */}
      <div data-tauri-drag-region className="absolute left-24 flex items-center gap-2 text-[15px] font-semibold tracking-tight text-white/80">
        <img src="/icon.png" alt="" draggable={false} className="pointer-events-none size-7" />
        FreeMyMac
      </div>
      <nav
        aria-label={t('Navigation principale')}
        className="flex items-center gap-1 rounded-full border border-white/10 bg-white/[0.08] p-1.5 shadow-[0_20px_50px_-20px_rgba(0,0,0,0.8)] backdrop-blur-2xl backdrop-saturate-150"
      >
        {TABS.map((tab, i) => (
          <button
            key={tab.id}
            type="button"
            data-focusable
            aria-current={screen === tab.id ? 'page' : undefined}
            title={`${tab.label} (⌘${i + 1})`}
            onClick={() => go(tab.id)}
            className="relative rounded-full px-5 py-2 text-[15px] font-semibold outline-none transition-transform focus-visible:scale-110"
          >
            {screen === tab.id && (
              <motion.span
                layoutId="nav-pill"
                className="absolute inset-0 rounded-full bg-white"
                transition={{ type: 'spring', stiffness: 400, damping: 34 }}
              />
            )}
            <span className={`relative ${screen === tab.id ? 'text-black' : 'text-white/75 hover:text-white'}`}>
              {tab.label}
            </span>
          </button>
        ))}
      </nav>
      <div className="absolute right-8">
        <DryRunBadge />
      </div>
    </header>
  )
}
