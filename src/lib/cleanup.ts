// Calculs partagés autour des catégories de nettoyage.

import type { CleanupCategory, CleanupItem } from '../types/ui'

/** Vrai si l'élément peut être coché (Docker se nettoie à la main). */
export const selectable = (i: CleanupItem) => !i.manual

/**
 * Ce qui se libère sans risque : éléments cochés d'office, recréés par les apps ou
 * les outils. Les fichiers personnels (doublons, gros fichiers, restes) et la
 * Corbeille n'y comptent pas.
 */
export function safeBytes(cats: CleanupCategory[]): number {
  return cats
    .filter((c) => !c.permanent && c.group !== 'files')
    .flatMap((c) => c.items)
    .filter((i) => i.preselected && selectable(i))
    .reduce((s, i) => s + i.sizeBytes, 0)
}

export const totalBytes = (c: CleanupCategory) => c.items.reduce((s, i) => s + i.sizeBytes, 0)
