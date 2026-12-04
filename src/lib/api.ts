// Client IPC typé. Dans Tauri, appelle le backend Rust ; dans un simple
// navigateur (`npm run dev`), bascule sur `mock-api` pour travailler l'UI.

import type { ActionPlan } from '../bindings/ActionPlan'
import type { AppInfo } from '../bindings/AppInfo'
import type { BackendInfo } from '../bindings/BackendInfo'
import type { DiskUsage } from '../bindings/DiskUsage'
import type { ExecutionReport } from '../bindings/ExecutionReport'
import type { JournalEntry } from '../bindings/JournalEntry'
import type { DiskEntry } from '../bindings/DiskEntry'
import type { DiskScanProgress } from '../bindings/DiskScanProgress'
import type { DiskSummary } from '../bindings/DiskSummary'
import type { ScanProgress } from '../bindings/ScanProgress'
import type { TrashPreview } from '../bindings/TrashPreview'
import type { Settings } from '../bindings/Settings'
import type { SystemStatus } from '../bindings/SystemStatus'
import type { CleanupCategory, Leftover, SimReport, StartupItem, UninstallPreview } from '../types/ui'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { mockEvents, mockInvoke, mockJournal, prepareUninstallPreview, sim } from './mock-api'

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) {
    return invoke<T>(cmd, args)
  }
  return mockInvoke<T>(cmd, args)
}

/** Exécution pas encore écrite en Rust (étape 4) : toujours simulée. */
const simulated = <T>(cmd: string, args?: Record<string, unknown>) => mockInvoke<T>(cmd, args)

// Dans Tauri, l'analyse est réelle : on la transmet à la simulation pour qu'elle
// travaille sur les vrais éléments (sans jamais les toucher).
if (isTauri) {
  sim.apps = []
  sim.cleanup = []
  sim.startup = []
  sim.leftovers = (chosen) =>
    call<Record<string, Leftover[]>>('scan_leftovers', { appIds: chosen.map((a) => a.id) })
}

/** Suit la progression de l'analyse (événement `scan-progress` du backend). */
export async function onScanProgress(cb: (p: ScanProgress) => void): Promise<() => void> {
  if (!isTauri) return () => {}
  const { listen } = await import('@tauri-apps/api/event')
  return listen<ScanProgress>('scan-progress', (e) => cb(e.payload))
}

/** Écoute un événement du backend (ou de la maquette dans un navigateur). */
async function on<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  if (!isTauri) {
    const h = (e: Event) => cb((e as CustomEvent<T>).detail)
    mockEvents.addEventListener(event, h)
    return () => mockEvents.removeEventListener(event, h)
  }
  const { listen } = await import('@tauri-apps/api/event')
  return listen<T>(event, (e) => cb(e.payload))
}

export const onDiskProgress = (cb: (p: DiskScanProgress) => void) => on('disk-scan-progress', cb)
export const onDiskDone = (cb: (s: DiskSummary) => void) => on('disk-scan-done', cb)

/** Chemin d'icône local → URL affichable dans la WebView (protocole asset). */
export function iconUrl(path: string): string {
  return isTauri && path.startsWith('/') ? convertFileSrc(path) : path
}

export const api = {
  backendInfo: () => call<BackendInfo>('backend_info'),
  getSettings: () => call<Settings>('get_settings'),
  setDryRun: (enabled: boolean, confirmation?: string) =>
    call<Settings>('set_dry_run', { enabled, confirmation: confirmation ?? null }),
  listApps: async (refresh = false) => {
    const apps = await call<AppInfo[]>('list_apps', { refresh })
    sim.apps = apps
    return apps
  },
  diskUsage: () => call<DiskUsage>('disk_usage'),
  systemStatus: () => call<SystemStatus>('system_status'),
  readJournal: async (limit = 200) => {
    const entries = await call<JournalEntry[]>('read_journal', { limit })
    if (!isTauri) return entries
    // Dans Tauri, on ajoute les actions simulées en attendant l'étape 4.
    return [...entries, ...mockJournal].sort((a, b) => b.at.localeCompare(a.at)).slice(0, limit)
  },
  getPlan: (planId: string) => call<ActionPlan>('get_plan', { planId }),
  executePlan: (planId: string) => call<ExecutionReport>('execute_plan', { planId }),

  prepareUninstall: (appIds: string[]) =>
    isTauri ? prepareUninstallPreview(appIds) : simulated<UninstallPreview>('prepare_uninstall', { appIds }),
  executeUninstall: (planId: string, leftoverIds: string[]) =>
    simulated<SimReport>('execute_uninstall', { planId, leftoverIds }),
  listCleanup: async () => {
    if (!isTauri) return simulated<CleanupCategory[]>('list_cleanup')
    const cats = await call<CleanupCategory[]>('scan_cleanup')
    sim.cleanup = cats
    return cats
  },
  executeCleanup: (itemIds: string[]) => simulated<SimReport>('execute_cleanup', { itemIds }),
  listStartup: async () => {
    if (!isTauri) return simulated<StartupItem[]>('list_startup')
    const real = await call<StartupItem[]>('list_startup')
    // Les bascules simulées restent visibles tant que l'app est ouverte.
    const toggled = new Map(sim.startup.map((s) => [s.id, s.enabled]))
    sim.startup = real.map((s) => ({ ...s, enabled: toggled.get(s.id) ?? s.enabled }))
    return sim.startup.map((s) => ({ ...s }))
  },
  // --- Disque complet ---
  diskScanStart: (root?: string) => call<void>('disk_scan_start', { root: root ?? null }),
  diskScanCancel: () => call<void>('disk_scan_cancel'),
  diskScanProgress: () => call<DiskScanProgress | null>('disk_scan_progress'),
  diskSummary: () => call<DiskSummary | null>('disk_summary'),
  diskChildren: (path: string) => call<DiskEntry[]>('disk_children', { path }),
  diskPlanTrash: (paths: string[]) => call<TrashPreview>('disk_plan_trash', { paths }),
  diskForget: (paths: string[]) => call<DiskSummary | null>('disk_forget', { paths }),
  revealInFinder: (path: string) => call<void>('reveal_in_finder', { path }),
  openFullDiskAccessSettings: () => call<void>('open_full_disk_access_settings'),
  revealSelf: () => call<void>('reveal_self'),

  setStartupEnabled: (id: string, enabled: boolean) =>
    simulated<StartupItem>('set_startup_enabled', { id, enabled }),
}
