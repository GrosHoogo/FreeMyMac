// Données fictives pour le nettoyage, le démarrage et les restes d'apps.

import type { AppInfo } from '../bindings/AppInfo'
import type { CleanupCategory, Leftover, StartupItem } from '../types/ui'
import { plural, t } from '../i18n'

const GB = 1e9
const MB = 1e6

/** Pseudo-aléatoire déterministe : mêmes chiffres à chaque lancement. */
function seeded(s: string): number {
  let h = 2166136261
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619)
  return ((h >>> 0) % 10_000) / 10_000
}

/** Restes plausibles d'une app, dérivés de son identifiant et de son nom. */
export function mockLeftovers(app: AppInfo): Leftover[] {
  if (!app.bundleId || app.source === 'steam' || app.source === 'epic') return []
  const id = app.bundleId
  const n = app.name
  const r = (k: string, max: number) => Math.round(seeded(id + k) * max)
  const list: Leftover[] = [
    {
      id: `${app.id}-support`,
      appId: app.id,
      path: `~/Library/Application Support/${n}`,
      kind: 'applicationSupport',
      sizeBytes: r('s', 900 * MB) + 2 * MB,
      confidence: 'medium',
      reason: t('Dossier portant le nom de l’app « {name} »', { name: n }),
      needsAdmin: false,
    },
    {
      id: `${app.id}-caches`,
      appId: app.id,
      path: `~/Library/Caches/${id}`,
      kind: 'caches',
      sizeBytes: r('c', 600 * MB) + MB,
      confidence: 'high',
      reason: t('Correspond exactement à l’identifiant {id}', { id }),
      needsAdmin: false,
    },
    {
      id: `${app.id}-prefs`,
      appId: app.id,
      path: `~/Library/Preferences/${id}.plist`,
      kind: 'preferences',
      sizeBytes: r('p', 80_000) + 1_000,
      confidence: 'high',
      reason: t('Correspond exactement à l’identifiant {id}', { id }),
      needsAdmin: false,
    },
    {
      id: `${app.id}-state`,
      appId: app.id,
      path: `~/Library/Saved Application State/${id}.savedState`,
      kind: 'savedState',
      sizeBytes: r('st', 400_000) + 4_000,
      confidence: 'high',
      reason: t('Correspond exactement à l’identifiant {id}', { id }),
      needsAdmin: false,
    },
    {
      id: `${app.id}-logs`,
      appId: app.id,
      path: `~/Library/Logs/${n}`,
      kind: 'logs',
      sizeBytes: r('l', 40 * MB) + 10_000,
      confidence: 'medium',
      reason: t('Dossier portant le nom de l’app « {name} »', { name: n }),
      needsAdmin: false,
    },
  ]
  if (app.source === 'appStore') {
    list.push({
      id: `${app.id}-container`,
      appId: app.id,
      path: `~/Library/Containers/${id}`,
      kind: 'containers',
      sizeBytes: r('ct', 1.5 * GB) + 5 * MB,
      confidence: 'high',
      reason: t('Conteneur sandbox créé par macOS pour cette app'),
      needsAdmin: false,
    })
  }
  if (id === 'com.docker.docker' || id === 'us.zoom.xos' || id === 'com.adobe.Photoshop') {
    list.push(
      {
        id: `${app.id}-agent`,
        appId: app.id,
        path: `~/Library/LaunchAgents/${id}.updater.plist`,
        kind: 'launchAgent',
        sizeBytes: 1_200,
        confidence: 'high',
        reason: t("Service de mise à jour lancé à l'ouverture de session"),
        needsAdmin: false,
      },
      {
        id: `${app.id}-helper`,
        appId: app.id,
        path: `/Library/PrivilegedHelperTools/${id}.helper`,
        kind: 'helper',
        sizeBytes: 3 * MB,
        confidence: 'high',
        reason: t('Outil privilégié installé par l’app'),
        needsAdmin: true,
      },
    )
  }
  return list
}

export const mockCleanup: CleanupCategory[] = [
  {
    id: 'caches',
    title: t('Caches des applications'),
    description: t('Fichiers temporaires que les apps recréent au besoin.'),
    accentColor: '#3B82F6',
    icon: 'caches',
    group: 'system',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'c1', label: 'Google Chrome', path: '~/Library/Caches/Google/Chrome', sizeBytes: 2.8 * GB, modifiedAt: '2026-12-04T09:00:00Z', preselected: true },
      { id: 'c2', label: 'Spotify', path: '~/Library/Caches/com.spotify.client', sizeBytes: 1.9 * GB, modifiedAt: '2026-12-02T18:00:00Z', preselected: true },
      { id: 'c3', label: 'Slack', path: '~/Library/Caches/com.tinyspeck.slackmacgap', sizeBytes: 640 * MB, modifiedAt: '2026-12-04T08:00:00Z', preselected: true },
      { id: 'c4', label: 'Figma', path: '~/Library/Caches/com.figma.Desktop', sizeBytes: 410 * MB, modifiedAt: '2026-12-03T15:00:00Z', preselected: true },
    ],
  },
  {
    id: 'downloads',
    title: t('Vieux installeurs'),
    description: t('Fichiers .dmg, .pkg et .zip de plus de 30 jours dans Téléchargements.'),
    accentColor: '#F59E0B',
    icon: 'downloads',
    group: 'system',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'd1', label: 'Xcode_16.2.xip', path: '~/Downloads/Xcode_16.2.xip', sizeBytes: 3.4 * GB, modifiedAt: '2025-01-18T10:00:00Z', preselected: true },
      { id: 'd2', label: 'Docker.dmg', path: '~/Downloads/Docker.dmg', sizeBytes: 590 * MB, modifiedAt: '2024-05-14T10:00:00Z', preselected: true },
      { id: 'd3', label: 'Figma.dmg', path: '~/Downloads/Figma.dmg', sizeBytes: 210 * MB, modifiedAt: '2024-02-10T10:00:00Z', preselected: true },
      { id: 'd4', label: 'zoomusInstaller.pkg', path: '~/Downloads/zoomusInstaller.pkg', sizeBytes: 98 * MB, modifiedAt: '2022-03-15T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'logs',
    title: t('Journaux'),
    description: t('Fichiers de logs des apps et rapports de plantage anciens.'),
    accentColor: '#8B5CF6',
    icon: 'logs',
    group: 'system',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'l1', label: t('Logs utilisateur'), path: '~/Library/Logs', sizeBytes: 820 * MB, modifiedAt: '2026-12-04T08:00:00Z', preselected: true },
      { id: 'l2', label: t('Rapports de diagnostic'), path: '~/Library/Logs/DiagnosticReports', sizeBytes: 140 * MB, modifiedAt: '2026-11-21T08:00:00Z', preselected: true },
    ],
  },
  {
    id: 'trash',
    title: t('Corbeille'),
    description: t('Vider la Corbeille est définitif : ces fichiers ne pourront pas être récupérés.'),
    accentColor: '#EF4444',
    icon: 'trash',
    group: 'system',
    permanent: true,
    needsAdmin: false,
    items: [
      { id: 't1', label: plural(214, '{n} élément', '{n} éléments'), path: '~/.Trash', sizeBytes: 4.6 * GB, modifiedAt: '2026-12-01T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'large',
    title: t('Gros fichiers'),
    description: t('Fichiers de plus de 100 Mo, à filtrer par taille, ancienneté ou dossier. Jamais cochés d’office.'),
    accentColor: '#14B8A6',
    icon: 'large',
    group: 'files',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'g1', label: 'montage_final_v3.mov', path: '~/Movies/montage_final_v3.mov', sizeBytes: 24.1 * GB, modifiedAt: '2023-08-09T10:00:00Z', openedAt: '2024-01-12T10:00:00Z', preselected: false },
      { id: 'g2', label: 'ubuntu-24.04-desktop-arm64.iso', path: '~/Downloads/ubuntu-24.04-desktop-arm64.iso', sizeBytes: 6.1 * GB, modifiedAt: '2024-06-02T10:00:00Z', preselected: false },
      { id: 'g4', label: 'rushes_tournage.zip', path: '~/Downloads/rushes_tournage.zip', sizeBytes: 2.2 * GB, modifiedAt: '2026-10-02T10:00:00Z', openedAt: '2026-10-03T10:00:00Z', preselected: false },
      { id: 'g5', label: 'podcast_ep12.wav', path: '~/Movies/podcast_ep12.wav', sizeBytes: 740 * MB, modifiedAt: '2025-02-14T10:00:00Z', openedAt: '2025-02-15T10:00:00Z', preselected: false },
      { id: 'g6', label: 'Figma-export.sketch', path: '~/Downloads/Figma-export.sketch', sizeBytes: 310 * MB, modifiedAt: '2026-11-20T10:00:00Z', preselected: false },
      { id: 'g7', label: 'presentation.key', path: '~/Downloads/presentation.key', sizeBytes: 160 * MB, modifiedAt: '2023-05-04T10:00:00Z', openedAt: '2023-05-04T10:00:00Z', preselected: false },
      { id: 'g3', label: t('Sauvegarde iPhone'), path: '~/Library/Application Support/MobileSync/Backup', sizeBytes: 38.5 * GB, modifiedAt: '2025-04-30T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'duplicates',
    title: t('Fichiers en double'),
    description: t('Copies strictement identiques (comparées octet par octet). La plus récente de chaque groupe est gardée ; les autres sont proposées.'),
    accentColor: '#EC4899',
    icon: 'duplicates',
    group: 'files',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'u1', label: 'vacances_2025.mp4', path: '~/Downloads/vacances_2025.mp4', keep: '~/Movies/vacances_2025.mp4', sizeBytes: 3.8 * GB, modifiedAt: '2025-08-20T10:00:00Z', preselected: true },
      { id: 'u2', label: 'vacances_2025 (1).mp4', path: '~/Downloads/vacances_2025 (1).mp4', keep: '~/Movies/vacances_2025.mp4', sizeBytes: 3.8 * GB, modifiedAt: '2025-08-19T10:00:00Z', preselected: true },
      { id: 'u3', label: 'Contrat signé.pdf', path: '~/Downloads/Contrat signé.pdf', keep: '~/Downloads/Admin/Contrat signé.pdf', sizeBytes: 9 * MB, modifiedAt: '2026-03-02T10:00:00Z', preselected: true },
      { id: 'u4', label: 'IMG_4821.HEIC', path: '~/Downloads/IMG_4821.HEIC', keep: '~/Movies/Photos/IMG_4821.HEIC', sizeBytes: 3 * MB, modifiedAt: '2026-07-09T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'orphans',
    title: t('Restes d’apps supprimées'),
    description: t('Fichiers d’apps qui ne sont plus installées, d’aucun éditeur encore présent sur le Mac. À vérifier : rien n’est coché d’office.'),
    accentColor: '#A855F7',
    icon: 'orphans',
    group: 'files',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'o1', label: 'com.tinyspeck.slackmacgap', path: '~/Library/Application Support/com.tinyspeck.slackmacgap', detail: 'Application Support', sizeBytes: 412 * MB, modifiedAt: '2025-01-10T10:00:00Z', preselected: false },
      { id: 'o2', label: 'us.zoom.xos', path: '~/Library/Caches/us.zoom.xos', detail: 'Caches', sizeBytes: 96 * MB, modifiedAt: '2024-11-02T10:00:00Z', preselected: false },
      { id: 'o3', label: 'com.skype.skype.plist', path: '~/Library/Preferences/com.skype.skype.plist', detail: 'Preferences', sizeBytes: 12000, modifiedAt: '2023-09-14T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'xcode',
    title: 'Xcode',
    description: t('Recréés au prochain build : builds intermédiaires, symboles et caches de simulateurs. Les archives ne sont pas cochées.'),
    accentColor: '#1C7CF4',
    icon: 'xcode',
    group: 'developer',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'x1', label: t('DerivedData (builds intermédiaires)'), path: '~/Library/Developer/Xcode/DerivedData', sizeBytes: 18.4 * GB, modifiedAt: '2026-11-29T20:00:00Z', preselected: true },
      { id: 'x4', label: t('Symboles des appareils iOS'), path: '~/Library/Developer/Xcode/iOS DeviceSupport', sizeBytes: 6.2 * GB, modifiedAt: '2024-02-02T10:00:00Z', preselected: true },
      { id: 'x3', label: t('Archives d’apps'), path: '~/Library/Developer/Xcode/Archives', sizeBytes: 3.1 * GB, modifiedAt: '2024-10-14T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'simulators',
    title: t('Anciens simulateurs'),
    description: t('Simulateurs dont la version d’iOS n’est plus installée : ils ne peuvent plus démarrer.'),
    accentColor: '#6366F1',
    icon: 'simulator',
    group: 'developer',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'm1', label: 'iPhone 15 Pro (iOS 17.5)', path: '~/Library/Developer/CoreSimulator/Devices/4F1C2A9E', sizeBytes: 4.1 * GB, modifiedAt: '2025-03-04T10:00:00Z', preselected: true },
      { id: 'm2', label: 'iPad Air 11-inch (M2) (iOS 17.5)', path: '~/Library/Developer/CoreSimulator/Devices/9B0D77E1', sizeBytes: 3.3 * GB, modifiedAt: '2025-03-04T10:00:00Z', preselected: true },
      { id: 'm3', label: 'iPhone 14 (iOS 16.4)', path: '~/Library/Developer/CoreSimulator/Devices/C2E8104B', sizeBytes: 2.3 * GB, modifiedAt: '2024-05-18T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'projects',
    title: t('Dépendances des projets'),
    description: t('Dossiers node_modules et target (Rust), recréés par npm install ou cargo build. Cochés seulement pour les projets inactifs depuis 30 jours.'),
    accentColor: '#22C55E',
    icon: 'projects',
    group: 'developer',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'p1', label: 'api-server · target', path: '~/code/api-server/target', detail: t('Recréé par « {tool} »', { tool: 'cargo build' }), sizeBytes: 7.9 * GB, modifiedAt: '2026-05-10T10:00:00Z', preselected: true },
      { id: 'p2', label: 'portfolio · node_modules', path: '~/code/portfolio/node_modules', detail: t('Recréé par « {tool} »', { tool: 'npm install' }), sizeBytes: 1.4 * GB, modifiedAt: '2026-04-01T10:00:00Z', preselected: true },
      { id: 'p3', label: 'dashboard · node_modules', path: '~/code/dashboard/node_modules', detail: t('Recréé par « {tool} »', { tool: 'npm install' }), sizeBytes: 860 * MB, modifiedAt: '2026-12-03T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'packages',
    title: t('Caches des gestionnaires de paquets'),
    description: t('Homebrew, npm, Yarn, Cargo, pip… Les paquets sont retéléchargés au besoin.'),
    accentColor: '#F97316',
    icon: 'packages',
    group: 'developer',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'k1', label: 'npm', path: '~/.npm/_cacache', sizeBytes: 3.2 * GB, modifiedAt: '2026-12-03T10:00:00Z', preselected: true },
      { id: 'k2', label: 'Homebrew', path: '~/Library/Caches/Homebrew', sizeBytes: 2.3 * GB, modifiedAt: '2026-11-30T10:00:00Z', preselected: true },
      { id: 'k3', label: t('Cargo (paquets téléchargés)'), path: '~/.cargo/registry/cache', sizeBytes: 640 * MB, modifiedAt: '2026-11-28T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'docker',
    title: 'Docker',
    description: t('Images, conteneurs et volumes. À nettoyer avec Docker lui-même : FreeMyMac ne touche pas à son disque virtuel.'),
    accentColor: '#2496ED',
    icon: 'docker',
    group: 'developer',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'w1', label: t('Disque virtuel de Docker'), path: '~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw', manual: 'docker system prune -a', sizeBytes: 14.6 * GB, modifiedAt: '2026-12-04T10:00:00Z', preselected: false },
    ],
  },
]

export const mockStartup: StartupItem[] = [
  { id: 's1', name: 'Spotify', publisher: 'Spotify AB', kind: 'loginItem', path: '/Applications/Spotify.app', enabled: true, scope: 'user', accentColor: '#1DB954' },
  { id: 's2', name: 'Discord', publisher: 'Discord Inc.', kind: 'loginItem', path: '/Applications/Discord.app', enabled: true, scope: 'user', accentColor: '#5865F2' },
  { id: 's3', name: 'Docker Desktop', publisher: 'Docker Inc.', kind: 'loginItem', path: '/Applications/Docker.app', enabled: false, scope: 'user', accentColor: '#2496ED' },
  { id: 's4', name: 'Google Updater', publisher: 'Google LLC', kind: 'launchAgent', path: '~/Library/LaunchAgents/com.google.GoogleUpdater.wake.plist', enabled: true, scope: 'user', accentColor: '#FBBC05' },
  { id: 's5', name: 'Zoom Updater', publisher: 'Zoom Video Communications', kind: 'launchAgent', path: '~/Library/LaunchAgents/us.zoom.updater.plist', enabled: true, scope: 'user', accentColor: '#2D8CFF' },
  { id: 's6', name: 'Adobe Creative Cloud', publisher: 'Adobe', kind: 'launchAgent', path: '/Library/LaunchAgents/com.adobe.AdobeCreativeCloud.plist', enabled: true, scope: 'system', accentColor: '#DA1F26' },
  { id: 's7', name: 'Microsoft AutoUpdate', publisher: 'Microsoft Corporation', kind: 'launchDaemon', path: '/Library/LaunchDaemons/com.microsoft.autoupdate.helper.plist', enabled: true, scope: 'system', accentColor: '#2B7CD3' },
  { id: 's8', name: 'Docker vmnetd', publisher: 'Docker Inc.', kind: 'launchDaemon', path: '/Library/LaunchDaemons/com.docker.vmnetd.plist', enabled: true, scope: 'system', accentColor: '#2496ED' },
]
