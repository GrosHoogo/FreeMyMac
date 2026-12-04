// Libellés partagés entre écrans.

import type { AppInfo } from '../bindings/AppInfo'
import type { Screen } from '../store/app'
import { t } from '../i18n'

export const TABS: { id: Screen; label: string }[] = [
  { id: 'home', label: t('Accueil') },
  { id: 'apps', label: t('Applications') },
  { id: 'disk', label: t('Disque') },
  { id: 'cleanup', label: t('Nettoyage') },
  { id: 'startup', label: t('Démarrage') },
  { id: 'journal', label: t('Journal') },
  { id: 'settings', label: t('Réglages') },
]

export const CATEGORY_LABEL: Record<AppInfo['category'], string> = {
  productivity: t('Productivité'),
  developer: t('Développement'),
  creative: t('Création'),
  games: t('Jeux'),
  utilities: t('Utilitaires'),
  communication: t('Communication'),
  entertainment: t('Divertissement'),
  other: t('Autres'),
}
