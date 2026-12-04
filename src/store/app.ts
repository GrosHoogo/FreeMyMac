import { create } from 'zustand'
import type { AppInfo } from '../bindings/AppInfo'
import type { DiskUsage } from '../bindings/DiskUsage'
import type { ScanProgress } from '../bindings/ScanProgress'
import type { Settings } from '../bindings/Settings'
import type { SystemStatus } from '../bindings/SystemStatus'
import { autoScanPending, promptMode, setAutoScan } from '../lib/access'
import { api, onScanProgress } from '../lib/api'
import { useDisk } from './disk'
import type { CleanupCategory } from '../types/ui'
import { lang } from '../i18n'

export type Screen = 'home' | 'apps' | 'disk' | 'cleanup' | 'startup' | 'journal' | 'settings'

export type Sheet =
  | { type: 'app'; appId: string }
  | { type: 'uninstall'; appIds: string[] }
  | { type: 'suggestions' }
  | { type: 'cleanup'; categoryId: string }
  | null

export const DEFAULT_ACCENT = '#3B5BDB'

type State = {
  screen: Screen
  sheet: Sheet
  accent: string
  apps: AppInfo[]
  disk: DiskUsage | null
  cleanup: CleanupCategory[]
  /** Le nettoyage s'analyse en arrière-plan (quelques secondes). */
  cleanupLoading: boolean
  status: SystemStatus
  settings: Settings
  loading: boolean
  progress: ScanProgress | null
  error: string | null
  selection: Set<string>
  /** Fenêtre « Accès complet au disque » ouverte. */
  accessOpen: boolean

  openAccess: () => void
  closeAccess: () => void
  /** Accès accordé : on va sur « Disque » et on lance l'analyse complète. */
  afterAccessGranted: () => void
  /** Première analyse ; `refresh` relance tout (bouton « Réanalyser »). */
  load: (refresh?: boolean) => Promise<void>
  go: (s: Screen) => void
  open: (s: Sheet) => void
  close: () => void
  setAccent: (hex: string | null | undefined) => void
  toggleSelected: (id: string) => void
  clearSelection: () => void
  setSettings: (s: Settings) => void
  /** Retire des apps après une désinstallation (réelle ou simulée dans la maquette). */
  removeApps: (ids: string[]) => void
}

export const useApp = create<State>((set, get) => ({
  screen: 'home',
  sheet: null,
  accent: DEFAULT_ACCENT,
  apps: [],
  disk: null,
  cleanup: [],
  cleanupLoading: true,
  status: { fullDiskAccess: false },
  settings: { dryRun: true, language: lang(), accessPrompted: false },
  loading: true,
  progress: null,
  error: null,
  selection: new Set(),
  accessOpen: false,

  openAccess: () => set({ accessOpen: true }),
  closeAccess: () => set({ accessOpen: false }),
  afterAccessGranted: () => {
    setAutoScan(false)
    set({ screen: 'disk', sheet: null, accessOpen: false })
    useDisk.getState().scan()
    // L'inventaire profite aussi de l'accès (dates d'utilisation des apps App Store).
    api.listApps(true).then((apps) => set({ apps })).catch(() => {})
  },

  load: async (refresh = false) => {
    set({ loading: true, error: null, progress: null, cleanupLoading: true, selection: new Set() })
    const stop = await onScanProgress((progress) => set({ progress }))
    // Le backend produit ses textes (catégories, refus…) dans la langue de l'interface.
    await api.setLanguage(lang()).catch(() => {})
    try {
      const [apps, disk, settings, status] = await Promise.all([
        api.listApps(refresh),
        api.diskUsage(),
        api.getSettings(),
        api.systemStatus(),
      ])
      set({ apps, disk, settings, status, loading: false })
      if (!refresh) {
        if (status.fullDiskAccess && autoScanPending()) get().afterAccessGranted()
        // La demande ne s'ouvre d'elle-même qu'une fois, retenue par le backend
        // (settings.json) : quitter et rouvrir l'app ne la fait pas revenir.
        else if (!status.fullDiskAccess && !settings.accessPrompted && promptMode() === 'ask') {
          set({ accessOpen: true })
          api.markAccessPrompted().then((s) => set({ settings: s })).catch(() => {})
        }
      }
    } catch (e) {
      set({ error: String(e), loading: false })
    } finally {
      stop()
    }
    try {
      set({ cleanup: await api.listCleanup(refresh), cleanupLoading: false })
    } catch {
      set({ cleanup: [], cleanupLoading: false })
    }
  },
  go: (screen) => set({ screen, sheet: null, accent: DEFAULT_ACCENT }),
  open: (sheet) => set({ sheet }),
  close: () => set({ sheet: null }),
  setAccent: (hex) => set({ accent: hex ?? DEFAULT_ACCENT }),
  toggleSelected: (id) =>
    set((s) => {
      const next = new Set(s.selection)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return { selection: next }
    }),
  clearSelection: () => set({ selection: new Set() }),
  setSettings: (settings) => set({ settings }),
  removeApps: (ids) =>
    set((s) => ({
      apps: s.apps.filter((a) => !ids.includes(a.id)),
      selection: new Set([...s.selection].filter((id) => !ids.includes(id))),
    })),
}))
