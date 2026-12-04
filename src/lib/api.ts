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
import type { CleanupCategory, SimReport, StartupChange, StartupItem, UninstallPreview } from '../types/ui'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { mockEvents, mockInvoke } from './mock-api'

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) {
    return invoke<T>(cmd, args)
  }
  return mockInvoke<T>(cmd, args)
}

/** Rapport d'exécution → résultat affiché (ce qui serait libéré, en simulation). */
export function toSimReport(r: ExecutionReport): SimReport {
  return {
    dryRun: r.dryRun,
    outcomes: r.outcomes.map((o) => ({ target: o.target, status: o.status, message: o.message })),
    bytes: r.dryRun ? r.plannedBytes : r.freedBytes,
  }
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
  setLanguage: (language: string) => call<Settings>('set_language', { language }),
  setDryRun: (enabled: boolean, confirmation?: string) =>
    call<Settings>('set_dry_run', { enabled, confirmation: confirmation ?? null }),
  listApps: (refresh = false) => call<AppInfo[]>('list_apps', { refresh }),
  diskUsage: () => call<DiskUsage>('disk_usage'),
  systemStatus: () => call<SystemStatus>('system_status'),
  readJournal: (limit = 200) => call<JournalEntry[]>('read_journal', { limit }),
  getPlan: (planId: string) => call<ActionPlan>('get_plan', { planId }),
  executePlan: (planId: string) => call<ExecutionReport>('execute_plan', { planId }),

  // --- Désinstallation, nettoyage, démarrage : plans préparés et exécutés par le backend ---
  prepareUninstall: (appIds: string[]) => call<UninstallPreview>('prepare_uninstall', { appIds }),
  executeUninstall: async (planId: string, leftoverIds: string[]) =>
    toSimReport(await call<ExecutionReport>('execute_uninstall', { planId, leftoverIds })),
  listCleanup: (refresh = true) => call<CleanupCategory[]>('scan_cleanup', { refresh }),
  executeCleanup: async (itemIds: string[]) => toSimReport(await call<ExecutionReport>('execute_cleanup', { itemIds })),
  listStartup: () => call<StartupItem[]>('list_startup'),
  setStartupEnabled: (id: string, enabled: boolean) => call<StartupChange>('set_startup_enabled', { id, enabled }),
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
  /** En développement : ouvre FreeMyMac.app compilée à côté du programme. */
  openAppBundle: () => call<void>('open_app_bundle'),
  /** La demande d'accès a été montrée : elle ne s'ouvrira plus d'elle-même. */
  markAccessPrompted: () => call<Settings>('mark_access_prompted'),
  /** Retire l'accès complet au disque de FreeMyMac ; renvoie l'état relu. */
  revokeFullDiskAccess: () => call<SystemStatus>('revoke_full_disk_access'),
}
