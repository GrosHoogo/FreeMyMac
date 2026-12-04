// Libellés partagés entre écrans.

import type { AppInfo } from '../bindings/AppInfo'
import type { Screen } from '../store/app'

export const TABS: { id: Screen; label: string }[] = [
  { id: 'home', label: 'Accueil' },
  { id: 'apps', label: 'Applications' },
  { id: 'disk', label: 'Disque' },
  { id: 'cleanup', label: 'Nettoyage' },
  { id: 'startup', label: 'Démarrage' },
  { id: 'journal', label: 'Journal' },
  { id: 'settings', label: 'Réglages' },
]

export const CATEGORY_LABEL: Record<AppInfo['category'], string> = {
  productivity: 'Productivité',
  developer: 'Développement',
  creative: 'Création',
  games: 'Jeux',
  utilities: 'Utilitaires',
  communication: 'Communication',
  entertainment: 'Divertissement',
  other: 'Autres',
}
