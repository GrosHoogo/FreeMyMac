// Types propres à l'interface. Les données d'analyse viennent de `src/bindings/`
// (générés depuis `src-tauri/src/model.rs`).

// Types produits par le backend (générés depuis model.rs par ts-rs).
export type { Confidence } from '../bindings/Confidence'
export type { Leftover } from '../bindings/Leftover'
export type { LeftoverKind } from '../bindings/LeftoverKind'

export type { UninstallMethod } from '../bindings/UninstallMethod'
export type { UninstallTarget } from '../bindings/UninstallTarget'
export type { UninstallPreview } from '../bindings/UninstallPreview'
export type { StartupChange } from '../bindings/StartupChange'

export type { CleanupCategory } from '../bindings/CleanupCategory'
export type { CleanupItem } from '../bindings/CleanupItem'
export type { StartupItem } from '../bindings/StartupItem'
export type { StartupKind } from '../bindings/StartupKind'

/** Résultat affiché après une exécution (simulée ou réelle). */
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
