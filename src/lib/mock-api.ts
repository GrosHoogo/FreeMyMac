// Backend simulé pour travailler l'interface dans un navigateur (`npm run dev`),
// avec des données fictives. Dans l'app, tout passe par le backend Rust.
// Ne touche à rien : tout reste en mémoire.

import type { AppInfo } from '../bindings/AppInfo'
import type { ExecutionReport } from '../bindings/ExecutionReport'
import type { JournalEntry } from '../bindings/JournalEntry'
import type { Settings } from '../bindings/Settings'
import type { TrashPreview } from '../bindings/TrashPreview'
import apps from '../mocks/apps.json'
import { mockDiskChildren, mockDiskForget, mockDiskSize, mockDiskSummary } from '../mocks/disk'
import { mockCleanup, mockLeftovers, mockStartup } from '../mocks/system'
import type { CleanupCategory, StartupItem, UninstallMethod, UninstallPreview } from '../types/ui'
import { lang, t } from '../i18n'

const MOCK_PROMPTED = 'freemymac.mock.accessPrompted'
const settings: Settings = {
  dryRun: true,
  language: 'en',
  // Comme le vrai settings.json : retenu d'un lancement à l'autre.
  accessPrompted: typeof localStorage !== 'undefined' && localStorage.getItem(MOCK_PROMPTED) === '1',
}
const plans = new Map<string, UninstallPreview>()
const diskPlans = new Map<string, TrashPreview>()
let diskScanned = false
/** Maquette : l'accès est « accordé » quelques secondes après l'ouverture des Réglages. */
// `?fda` dans l'URL : démarre avec l'accès complet (captures d'écran de démonstration).
let mockFda = typeof location !== 'undefined' && new URLSearchParams(location.search).has('fda')

/** Événements simulés (progression de l'analyse du disque) pour le navigateur. */
export const mockEvents = new EventTarget()

const sim = {
  apps: apps as AppInfo[],
  cleanup: mockCleanup as CleanupCategory[],
  startup: mockStartup.map((s) => ({ ...s })) as StartupItem[],
}

function prepareUninstallPreview(appIds: string[]): UninstallPreview {
  const chosen = sim.apps.filter((a) => appIds.includes(a.id))
  const allowed = chosen.filter((a) => !a.protection)
  const preview: UninstallPreview = {
    planId: crypto.randomUUID(),
    targets: allowed.map((app) => ({ app, method: uninstallMethod(app), leftovers: mockLeftovers(app) })),
    refused: chosen.filter((a) => a.protection).map((app) => ({ app, reason: app.protection! })),
  }
  plans.set(preview.planId, preview)
  return preview
}

type Item = { target: string; bytes: number; refusal?: string }

/** Rapport au format du backend : simulé, ou refusé quand c'est le cas. */
function report(items: Item[]): ExecutionReport {
  const ok = items.filter((i) => !i.refusal)
  return {
    planId: crypto.randomUUID(),
    dryRun: settings.dryRun,
    freedBytes: 0,
    plannedBytes: ok.reduce((s, i) => s + i.bytes, 0),
    outcomes: items.map((i) => ({
      actionId: crypto.randomUUID(),
      target: i.target,
      status: i.refusal ? ('refused' as const) : ('simulated' as const),
      message: i.refusal ?? t('maquette : rien n’a été modifié'),
    })),
  }
}

/** Entrées de journal produites par les fonctions simulées. */
const mockJournal: JournalEntry[] = []

/** Phrase à taper pour désactiver la simulation (le backend accepte les deux langues). */
export const DISABLE_DRY_RUN_PHRASE = lang() === 'fr' ? 'JE COMPRENDS' : 'I UNDERSTAND'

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

function uninstallMethod(app: AppInfo): UninstallMethod {
  switch (app.source) {
    case 'homebrew':
      return { kind: 'brew', command: `brew uninstall --cask ${app.name.toLowerCase().replace(/\s+/g, '-')}` }
    case 'steam':
      return { kind: 'launcher', label: 'Steam' }
    case 'epic':
      return { kind: 'launcher', label: 'Epic Games Launcher' }
    case 'pkg':
      if (app.publisher === 'Adobe') return { kind: 'vendor', label: t('Désinstalleur Adobe Creative Cloud') }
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
      return { platform: 'navigateur (mock)', version: '0.1.0', dataDir: '—', bundled: !new URLSearchParams(location.search).has('devbin') } as T
    case 'get_settings':
      return { ...settings } as T
    case 'set_dry_run': {
      const enabled = Boolean(args.enabled)
      if (!enabled && !['JE COMPRENDS', 'I UNDERSTAND'].includes(String(args.confirmation ?? '').trim())) {
        throw t('Pour désactiver la simulation, tapez « {phrase} ».', { phrase: DISABLE_DRY_RUN_PHRASE })
      }
      settings.dryRun = enabled
      log('settings.dryRun', null, enabled ? 'enabled' : 'disabled')
      return { ...settings } as T
    }
    case 'set_language':
      settings.language = String(args.language)
      return { ...settings } as T
    case 'list_apps':
      return sim.apps as T
    case 'system_status':
      return { fullDiskAccess: mockFda } as T
    case 'disk_usage':
      return { totalBytes: 994_662_584_320, freeBytes: 118_111_600_640 } as T
    case 'read_journal':
      return mockJournal.slice(0, Number(args.limit ?? 200)) as T

    // --- Désinstallation ---
    case 'prepare_uninstall':
      return prepareUninstallPreview(args.appIds as string[]) as T
    case 'execute_uninstall': {
      const preview = plans.get(String(args.planId))
      plans.delete(String(args.planId))
      if (!preview) throw 'plan introuvable ou déjà exécuté'
      await delay(500)
      const keep = new Set(args.leftoverIds as string[])
      const items: Item[] = preview.targets.flatMap((tg) => [
        tg.method.kind === 'launcher' || tg.method.kind === 'vendor'
          ? { target: tg.app.path, bytes: 0, refusal: t('à désinstaller avec {label}', { label: tg.method.label }) }
          : { target: tg.app.path, bytes: tg.app.sizeBytes ?? 0 },
        ...tg.leftovers.filter((l) => keep.has(l.id)).map((l) => ({ target: l.path, bytes: l.sizeBytes })),
      ])
      items.forEach((i) => log('uninstall', i.target, i.refusal ? 'refused' : 'simulated'))
      return report(items) as T
    }

    // --- Nettoyage ---
    case 'scan_cleanup':
      await delay(500)
      return sim.cleanup as T
    case 'execute_cleanup': {
      const ids = new Set(args.itemIds as string[])
      const items = sim.cleanup.flatMap((c) => c.items).filter((i) => ids.has(i.id) && !i.manual)
      await delay(400)
      items.forEach((i) => log('cleanup', i.path, 'simulated'))
      return report(items.map((i) => ({ target: i.path, bytes: i.sizeBytes }))) as T
    }

    // --- Démarrage ---
    case 'list_startup':
      return sim.startup.map((s) => ({ ...s })) as T
    case 'set_startup_enabled': {
      const item = sim.startup.find((s) => s.id === args.id)
      if (!item) throw 'élément introuvable'
      log(args.enabled ? 'startup.enable' : 'startup.disable', item.path, 'simulated')
      // Comme le vrai backend en simulation : l'état ne change pas.
      return { item: { ...item }, outcome: report([{ target: item.path, bytes: 0 }]).outcomes[0] } as T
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
          preview.refused.push({ path: p, reason: t('dossier protégé (maquette)') })
          continue
        }
        preview.actions.push({
          id: crypto.randomUUID(),
          kind: 'moveToTrash',
          target: p,
          bundleId: null,
          sizeBytes: size,
          reason: t('choisi dans l’explorateur du disque'),
          needsAdmin: !p.startsWith('/Users/'),
          argument: null,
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
      const result: ExecutionReport = {
        planId: preview.planId,
        dryRun: settings.dryRun,
        freedBytes: 0,
        plannedBytes: preview.totalBytes,
        outcomes: preview.actions.map((a) => {
          log('MoveToTrash', a.target, 'simulated')
          return { actionId: a.id, target: a.target, status: 'simulated' as const, message: t('maquette : rien n’a été modifié') }
        }),
      }
      return result as T
    }
    case 'disk_forget':
      mockDiskForget(args.paths as string[])
      return mockDiskSummary() as T
    case 'mark_access_prompted':
      settings.accessPrompted = true
      localStorage.setItem(MOCK_PROMPTED, '1')
      return { ...settings } as T
    case 'revoke_full_disk_access':
      mockFda = false
      return { fullDiskAccess: mockFda } as T
    case 'open_full_disk_access_settings':
      setTimeout(() => (mockFda = true), 3000)
      return undefined as T
    case 'reveal_in_finder':
    case 'reveal_self':
    case 'open_app_bundle':
      return undefined as T
    default:
      throw `commande inconnue : ${cmd}`
  }
}
