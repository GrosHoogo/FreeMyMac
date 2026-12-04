// Types propres à l'interface. Les données d'analyse viennent de `src/bindings/`
// (générés depuis `src-tauri/src/model.rs`) ; l'exécution reste simulée jusqu'à l'étape 4.

import type { AppInfo } from '../bindings/AppInfo'

// Types produits par le backend (générés depuis model.rs par ts-rs).
export type { Confidence } from '../bindings/Confidence'
export type { Leftover } from '../bindings/Leftover'
export type { LeftoverKind } from '../bindings/LeftoverKind'
import type { Leftover } from '../bindings/Leftover'

export type UninstallMethod =
  | { kind: 'trash' }
  | { kind: 'brew'; command: string }
  | { kind: 'vendor'; label: string }
  | { kind: 'launcher'; label: string }

export type UninstallTarget = {
  app: AppInfo
  method: UninstallMethod
  leftovers: Leftover[]
}

export type UninstallPreview = {
  planId: string
  targets: UninstallTarget[]
  /** Apps demandées mais refusées (liste protégée). */
  refused: { app: AppInfo; reason: string }[]
}

export type { CleanupCategory } from '../bindings/CleanupCategory'
export type { CleanupItem } from '../bindings/CleanupItem'
export type { StartupItem } from '../bindings/StartupItem'
export type { StartupKind } from '../bindings/StartupKind'

export type SimOutcome = {
  target: string
  status: 'simulated' | 'done' | 'refused' | 'failed'
  message: string | null
}

export type SimReport = {
  dryRun: boolean
  outcomes: SimOutcome[]
  bytes: number
}
