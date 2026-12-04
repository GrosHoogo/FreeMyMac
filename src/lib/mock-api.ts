// Backend simulé. Sert dans deux cas :
// 1. en navigateur (`npm run dev`) pour toutes les commandes, avec des données fictives ;
// 2. dans Tauri, pour EXÉCUTER désinstallations, nettoyages et changements au démarrage
//    (étape 4). L'analyse y est réelle : `api.ts` remplace alors les données de `sim`.
// Ne touche à rien : tout reste en mémoire.

import type { AppInfo } from '../bindings/AppInfo'
import type { JournalEntry } from '../bindings/JournalEntry'
import type { Settings } from '../bindings/Settings'
import apps from '../mocks/apps.json'
import type { ExecutionReport } from '../bindings/ExecutionReport'
import type { TrashPreview } from '../bindings/TrashPreview'
import { mockDiskChildren, mockDiskForget, mockDiskSize, mockDiskSummary } from '../mocks/disk'
import { mockCleanup, mockLeftovers, mockStartup } from '../mocks/system'
import type {
  CleanupCategory,
  Leftover,
  SimReport,
  StartupItem,
  UninstallMethod,
  UninstallPreview,
} from '../types/ui'

const settings: Settings = { dryRun: true }
const plans = new Map<string, UninstallPreview>()
const diskPlans = new Map<string, TrashPreview>()
let diskScanned = false
/** Maquette : l'accès est « accordé » quelques secondes après l'ouverture des Réglages. */
let mockFda = false

/** Événements simulés (progression de l'analyse du disque) pour le navigateur. */
export const mockEvents = new EventTarget()

/** Données sur lesquelles travaille la simulation (fictives, ou réelles dans Tauri). */
export const sim = {
  apps: apps as AppInfo[],
  cleanup: mockCleanup as CleanupCategory[],
  startup: mockStartup.map((s) => ({ ...s })) as StartupItem[],
  leftovers: async (chosen: AppInfo[]): Promise<Record<string, Leftover[]>> =>
    Object.fromEntries(chosen.map((a) => [a.id, mockLeftovers(a)])),
}

/** Construit l'aperçu d'une désinstallation et le garde en attente d'exécution. */
export async function prepareUninstallPreview(appIds: string[]): Promise<UninstallPreview> {
  const chosen = sim.apps.filter((a) => appIds.includes(a.id))
  const allowed = chosen.filter((a) => !a.protection)
  const found = await sim.leftovers(allowed)
  const preview: UninstallPreview = {
    planId: crypto.randomUUID(),
    targets: allowed.map((app) => ({ app, method: uninstallMethod(app), leftovers: found[app.id] ?? [] })),
    refused: chosen.filter((a) => a.protection).map((app) => ({ app, reason: app.protection! })),
  }
  plans.set(preview.planId, preview)
  return preview
}

/** Entrées de journal produites par les fonctions simulées. */
export const mockJournal: JournalEntry[] = []

export const DISABLE_DRY_RUN_PHRASE = 'JE COMPRENDS'

function log(action: string, target: string | null, status: string, message: string | null = null) {
  mockJournal.unshift({
    at: new Date().toISOString(),
    dryRun: settings.dryRun,
    planId: null,
    action,
    target,
    status,
    message,
  })
}
log('app.start', null, 'ok', 'maquette : données fictives')

export function uninstallMethod(app: AppInfo): UninstallMethod {
  switch (app.source) {
    case 'homebrew':
      return { kind: 'brew', command: `brew uninstall --cask ${app.name.toLowerCase().replace(/\s+/g, '-')}` }
    case 'steam':
      return { kind: 'launcher', label: 'Steam' }
    case 'epic':
      return { kind: 'launcher', label: 'Epic Games Launcher' }
    case 'pkg':
      if (app.publisher === 'Adobe') return { kind: 'vendor', label: 'Désinstalleur Adobe Creative Cloud' }
      return { kind: 'trash' }
    default:
      return { kind: 'trash' }
  }
}

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms))

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  // Petite latence pour que l'UI gère les états de chargement.
  await delay(120)
  switch (cmd) {
    case 'backend_info':
      return { platform: 'navigateur (mock)', version: '0.1.0', dataDir: '—' } as T
    case 'get_settings':
      return { ...settings } as T
    case 'set_dry_run': {
      const enabled = Boolean(args.enabled)
      if (!enabled && String(args.confirmation ?? '').trim() !== DISABLE_DRY_RUN_PHRASE) {
        throw `Pour désactiver la simulation, tapez « ${DISABLE_DRY_RUN_PHRASE} ».`
      }
      settings.dryRun = enabled
      log('settings.dryRun', null, enabled ? 'enabled' : 'disabled')
      return { ...settings } as T
    }
    case 'list_apps':
      return sim.apps as T
    case 'system_status':
      return { fullDiskAccess: mockFda } as T
    case 'disk_usage':
      return { totalBytes: 994_662_584_320, freeBytes: 118_111_600_640 } as T
    case 'read_journal':
      return mockJournal.slice(0, Number(args.limit ?? 200)) as T

    // --- Désinstallation (étape 4 en Rust) ---
    case 'prepare_uninstall':
      return (await prepareUninstallPreview(args.appIds as string[])) as T
    case 'execute_uninstall': {
      const preview = plans.get(String(args.planId))
      plans.delete(String(args.planId))
      if (!preview) throw 'plan introuvable ou déjà exécuté'
      const keep = new Set(args.leftoverIds as string[])
      const report: SimReport = { dryRun: true, outcomes: [], bytes: 0 }
      for (const t of preview.targets) {
        await delay(350)
        report.outcomes.push({ target: t.app.path, status: 'simulated', message: 'simulation : rien n’a été modifié' })
        report.bytes += t.app.sizeBytes ?? 0
        log('uninstall', t.app.path, 'simulated')
        for (const l of t.leftovers.filter((l) => keep.has(l.id))) {
          report.outcomes.push({ target: l.path, status: 'simulated', message: null })
          report.bytes += l.sizeBytes
          log('moveToTrash', l.path, 'simulated')
        }
      }
      return report as T
    }

    // --- Nettoyage (étape 4 en Rust) ---
    case 'list_cleanup':
      await delay(500)
      return sim.cleanup as T
    case 'execute_cleanup': {
      const ids = new Set(args.itemIds as string[])
      const items = sim.cleanup.flatMap((c) => c.items).filter((i) => ids.has(i.id))
      const report: SimReport = { dryRun: true, outcomes: [], bytes: 0 }
      for (const i of items) {
        await delay(120)
        report.outcomes.push({ target: i.path, status: 'simulated', message: null })
        report.bytes += i.sizeBytes
        log('cleanup', i.path, 'simulated')
      }
      return report as T
    }

    // --- Démarrage (étape 4 en Rust) ---
    case 'list_startup':
      return sim.startup.map((s) => ({ ...s })) as T
    case 'set_startup_enabled': {
      const item = sim.startup.find((s) => s.id === args.id)
      if (!item) throw 'élément introuvable'
      item.enabled = Boolean(args.enabled)
      log(item.enabled ? 'startup.enable' : 'startup.disable', item.path, 'simulated')
      return { ...item } as T
    }
    // --- Disque complet (maquette navigateur) ---
    case 'disk_scan_start': {
      let files = 0
      const timer = setInterval(() => {
        files += 173_000
        if (files < 2_000_000) {
          mockEvents.dispatchEvent(
            new CustomEvent('disk-scan-progress', {
              detail: { files, bytes: files * 70_000, current: files < 900_000 ? '/Users/demo/Library' : '/System/Library' },
            }),
          )
          return
        }
        clearInterval(timer)
        diskScanned = true
        log('scan.disk', '/', 'ok', 'maquette')
        mockEvents.dispatchEvent(new CustomEvent('disk-scan-done', { detail: mockDiskSummary() }))
      }, 120)
      return undefined as T
    }
    case 'disk_scan_cancel':
    case 'disk_scan_progress':
      return null as T
    case 'disk_summary':
      return (diskScanned ? mockDiskSummary() : null) as T
    case 'disk_children':
      return mockDiskChildren(String(args.path)) as T
    case 'disk_plan_trash': {
      const paths = [...new Set(args.paths as string[])]
      const preview: TrashPreview = { planId: crypto.randomUUID(), actions: [], refused: [], totalBytes: 0 }
      for (const p of paths) {
        if (paths.some((o) => o !== p && p.startsWith(`${o}/`))) continue
        const size = mockDiskSize(p)
        if (p.startsWith('/System') || p.includes('Mobile Documents')) {
          preview.refused.push({ path: p, reason: 'dossier protégé (maquette)' })
          continue
        }
        preview.actions.push({
          id: crypto.randomUUID(),
          kind: 'moveToTrash',
          target: p,
          bundleId: null,
          sizeBytes: size,
          reason: 'choisi dans l’explorateur du disque',
          needsAdmin: !p.startsWith('/Users/'),
        })
        preview.totalBytes += size ?? 0
      }
      diskPlans.set(preview.planId, preview)
      return preview as T
    }
    case 'execute_plan': {
      const preview = diskPlans.get(String(args.planId))
      diskPlans.delete(String(args.planId))
      if (!preview) throw 'plan introuvable ou déjà exécuté'
      await delay(400)
      const report: ExecutionReport = {
        planId: preview.planId,
        dryRun: settings.dryRun,
        freedBytes: 0,
        outcomes: preview.actions.map((a) => {
          log('MoveToTrash', a.target, 'simulated')
          return a.needsAdmin
            ? { actionId: a.id, target: a.target, status: 'refused' as const, message: 'droits administrateur pas encore pris en charge' }
            : { actionId: a.id, target: a.target, status: 'simulated' as const, message: 'simulation : rien n’a été modifié' }
        }),
      }
      return report as T
    }
    case 'disk_forget':
      mockDiskForget(args.paths as string[])
      return mockDiskSummary() as T
    case 'open_full_disk_access_settings':
      setTimeout(() => (mockFda = true), 3000)
      return undefined as T
    case 'reveal_in_finder':
    case 'reveal_self':
      return undefined as T
    default:
      throw `commande inconnue : ${cmd}`
  }
}
