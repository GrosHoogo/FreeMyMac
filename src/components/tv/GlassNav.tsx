// Barre latérale flottante en verre dépoli : une icône par écran, libellé en infobulle.

import { motion } from 'framer-motion'
import { HardDrive, House, LayoutGrid, Rocket, ScrollText, Settings, Sparkles, type LucideIcon } from 'lucide-react'
import { TABS } from '../../lib/labels'
import { useApp } from '../../store/app'
import type { Screen } from '../../store/app'
import { DryRunBadge } from '../ui'
import { t } from '../../i18n'

/** Largeur réservée à la barre latérale (le contenu est décalé d'autant). */
export const SIDEBAR_WIDTH = 104

const TAB_STYLE: Record<Screen, { icon: LucideIcon; tint: string }> = {
  home: { icon: House, tint: 'from-sky-400 to-indigo-500 shadow-indigo-500/40' },
  apps: { icon: LayoutGrid, tint: 'from-blue-400 to-cyan-500 shadow-cyan-500/40' },
  disk: { icon: HardDrive, tint: 'from-violet-400 to-fuchsia-500 shadow-fuchsia-500/40' },
  cleanup: { icon: Sparkles, tint: 'from-emerald-400 to-green-600 shadow-emerald-500/40' },
  startup: { icon: Rocket, tint: 'from-amber-400 to-orange-600 shadow-orange-500/40' },
  journal: { icon: ScrollText, tint: 'from-teal-400 to-sky-600 shadow-teal-500/40' },
  settings: { icon: Settings, tint: 'from-zinc-300 to-zinc-500 shadow-zinc-400/30' },
}

function NavButton({ tab, index }: { tab: (typeof TABS)[number]; index: number }) {
  const screen = useApp((s) => s.screen)
  const go = useApp((s) => s.go)
  const active = screen === tab.id
  const { icon: Icon, tint } = TAB_STYLE[tab.id]
  return (
    <button
      type="button"
      data-focusable
      aria-label={tab.label}
      aria-current={active ? 'page' : undefined}
      onClick={() => go(tab.id)}
      className="group relative grid size-12 place-items-center rounded-2xl outline-none transition-transform focus-visible:scale-110"
    >
      {active && (
        <motion.span
          layoutId="nav-pill"
          className={`absolute inset-0 rounded-2xl bg-gradient-to-br shadow-lg ${tint}`}
          transition={{ type: 'spring', stiffness: 400, damping: 34 }}
        />
      )}
      {!active && <span className="absolute inset-0 rounded-2xl bg-white/0 transition-colors group-hover:bg-white/10" />}
      <Icon
        size={22}
        strokeWidth={2.1}
        className={`relative transition-colors ${active ? 'text-white' : 'text-white/55 group-hover:text-white'}`}
      />
      {/* Infobulle : libellé et raccourci. */}
      <span className="pointer-events-none absolute left-full top-1/2 ml-4 flex -translate-x-1 -translate-y-1/2 items-center gap-2 whitespace-nowrap rounded-xl border border-white/10 bg-black/80 px-3 py-1.5 text-[13px] font-semibold text-white opacity-0 shadow-xl backdrop-blur-xl transition-all group-hover:translate-x-0 group-hover:opacity-100 group-focus-visible:translate-x-0 group-focus-visible:opacity-100">
        {tab.label}
        <kbd className="font-sans text-white/40">⌘{index + 1}</kbd>
      </span>
    </button>
  )
}

export function GlassNav() {
  const main = TABS.filter((tab) => tab.id !== 'settings')
  const settingsIndex = TABS.findIndex((tab) => tab.id === 'settings')
  return (
    <>
      {/* Bande du haut : déplacer la fenêtre, et le mode actuel à droite. */}
      <div data-tauri-drag-region className="fixed inset-x-0 top-0 z-20 h-12" />
      <div className="fixed right-8 top-7 z-30">
        <DryRunBadge />
      </div>

      <aside
        data-tauri-drag-region
        style={{ width: SIDEBAR_WIDTH }}
        className="fixed inset-y-0 left-0 z-30 flex flex-col items-center pb-6 pt-14"
      >
        <nav
          aria-label={t('Navigation principale')}
          className="flex w-[72px] flex-1 flex-col items-center gap-2 rounded-[28px] border border-white/10 bg-white/[0.06] py-4 shadow-[0_30px_60px_-25px_rgba(0,0,0,0.9)] backdrop-blur-2xl backdrop-saturate-150"
        >
          <img src="/icon.png" alt="FreeMyMac" draggable={false} className="pointer-events-none mb-3 size-10" />
          <div className="mb-1 h-px w-8 bg-white/10" />
          {main.map((tab) => (
            <NavButton key={tab.id} tab={tab} index={TABS.indexOf(tab)} />
          ))}
          <div className="flex-1" />
          {settingsIndex >= 0 && <NavButton tab={TABS[settingsIndex]} index={settingsIndex} />}
        </nav>
      </aside>
    </>
  )
}
