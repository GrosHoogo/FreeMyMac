import { AnimatePresence, motion, MotionConfig } from 'framer-motion'
import { Trash2 } from 'lucide-react'
import { useEffect, useMemo } from 'react'
import { AccessSheet } from './components/AccessSheet'
import { AppDetailSheet } from './components/sheets/AppDetailSheet'
import { CleanupSheet } from './components/sheets/CleanupSheet'
import { SuggestionsSheet } from './components/sheets/SuggestionsSheet'
import { UninstallSheet } from './components/sheets/UninstallSheet'
import { AmbientBackground } from './components/tv/AmbientBackground'
import { GlassNav, SIDEBAR_WIDTH } from './components/tv/GlassNav'
import { TABS } from './lib/labels'
import { SelectionBar } from './components/ui'
import { useSpatialNav } from './hooks/useSpatialNav'
import { formatBytes } from './lib/format'
import { Apps } from './screens/Apps'
import { Cleanup } from './screens/Cleanup'
import { Dashboard } from './screens/Dashboard'
import { Disk } from './screens/Disk'
import { Journal } from './screens/Journal'
import { Settings } from './screens/Settings'
import { Startup } from './screens/Startup'
import { useApp } from './store/app'
import { plural, t } from './i18n'

const SCREENS = { home: Dashboard, apps: Apps, disk: Disk, cleanup: Cleanup, startup: Startup, journal: Journal, settings: Settings }

function AppsSelectionBar() {
  const selection = useApp((s) => s.selection)
  const apps = useApp((s) => s.apps)
  const open = useApp((s) => s.open)
  const clear = useApp((s) => s.clearSelection)
  const size = apps.filter((a) => selection.has(a.id)).reduce((s, a) => s + (a.sizeBytes ?? 0), 0)
  const n = selection.size
  return (
    <SelectionBar
      open={n > 0}
      summary={
        <>
          <b className="text-white">{plural(n, '{n} app sélectionnée', '{n} apps sélectionnées')}</b> ·{' '}
          <b className="text-white">{formatBytes(size)}</b>
        </>
      }
      onClear={clear}
      action={{ label: t('Désinstaller…'), icon: <Trash2 size={17} />, onClick: () => open({ type: 'uninstall', appIds: [...selection] }) }}
    />
  )
}

/** Écran d'analyse : phase en cours et barre de progression réelle. */
function ScanScreen() {
  const p = useApp((s) => s.progress)
  const pct = p && p.total > 0 ? Math.min(1, p.done / p.total) : null
  return (
    <div className="px-16 pt-40">
      <p className="text-5xl font-bold tracking-tight text-white">{t('Analyse du Mac…')}</p>
      <p className="mt-4 h-7 text-xl text-white/60">
        {p ? p.phase : t('Préparation')}
        {p && p.total > 0 && <span className="text-white/40"> · {p.done} / {p.total}</span>}
      </p>
      <div className="mt-6 h-2 w-full max-w-2xl overflow-hidden rounded-full bg-white/10">
        <motion.div
          className="h-full rounded-full bg-white/80"
          animate={pct == null ? { x: ['-100%', '250%'] } : { x: 0, width: `${pct * 100}%` }}
          transition={pct == null ? { repeat: Infinity, duration: 1.4, ease: 'easeInOut' } : { duration: 0.2 }}
          style={pct == null ? { width: '40%' } : undefined}
        />
      </div>
      <p className="mt-4 h-5 max-w-2xl truncate font-mono text-xs text-white/35">{p?.current ?? ''}</p>
      <p className="mt-10 max-w-2xl text-white/45">{t('Lecture seule : rien n’est modifié pendant l’analyse.')}</p>
    </div>
  )
}

function ActiveSheet() {
  const sheet = useApp((s) => s.sheet)
  const cleanup = useApp((s) => s.cleanup)
  if (!sheet) return null
  switch (sheet.type) {
    case 'app':
      return <AppDetailSheet key={sheet.appId} appId={sheet.appId} />
    case 'uninstall':
      return <UninstallSheet key={sheet.appIds.join()} appIds={sheet.appIds} />
    case 'suggestions':
      return <SuggestionsSheet key="suggestions" />
    case 'cleanup': {
      const cat = cleanup.find((c) => c.id === sheet.categoryId)
      return cat ? <CleanupSheet key={cat.id} category={cat} /> : null
    }
  }
}

export default function App() {
  const screen = useApp((s) => s.screen)
  const load = useApp((s) => s.load)
  const loading = useApp((s) => s.loading)
  const error = useApp((s) => s.error)
  const accessOpen = useApp((s) => s.accessOpen)
  const closeAccess = useApp((s) => s.closeAccess)

  useEffect(() => {
    load()
  }, [load])

  const navOpts = useMemo(
    () => ({
      onEscape: () => {
        const s = useApp.getState()
        if (s.sheet) s.close()
        else if (s.selection.size) s.clearSelection()
        else if (s.screen !== 'home') s.go('home')
      },
      onTab: (i: number) => TABS[i] && useApp.getState().go(TABS[i].id),
    }),
    [],
  )
  useSpatialNav(navOpts)

  // Remonter en haut à chaque changement d'écran.
  useEffect(() => {
    window.scrollTo({ top: 0 })
  }, [screen])

  const Screen = SCREENS[screen]

  return (
    <MotionConfig reducedMotion="user">
      <AmbientBackground />
      <GlassNav />
      <main className="min-h-screen" style={{ paddingLeft: SIDEBAR_WIDTH }}>
        {error ? (
          <p className="px-16 pt-40 text-xl text-red-300">{t('Erreur : {e}', { e: error })}</p>
        ) : loading ? (
          <ScanScreen />
        ) : (
          <AnimatePresence mode="wait">
            <motion.div
              key={screen}
              initial={{ opacity: 0, y: 14 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -8 }}
              transition={{ duration: 0.25, ease: 'easeOut' }}
            >
              <Screen />
            </motion.div>
          </AnimatePresence>
        )}
      </main>
      <AppsSelectionBar />
      <AnimatePresence>
        <ActiveSheet />
      </AnimatePresence>
      <AnimatePresence>{accessOpen && <AccessSheet onClose={closeAccess} />}</AnimatePresence>
    </MotionConfig>
  )
}
