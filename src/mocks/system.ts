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
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'c1', label: 'Google Chrome', path: '~/Library/Caches/Google/Chrome', sizeBytes: 2.8 * GB, modifiedAt: '2026-12-04T09:00:00Z', preselected: true },
      { id: 'c2', label: 'Spotify', path: '~/Library/Caches/com.spotify.client', sizeBytes: 1.9 * GB, modifiedAt: '2026-12-02T18:00:00Z', preselected: true },
      { id: 'c3', label: 'Slack', path: '~/Library/Caches/com.tinyspeck.slackmacgap', sizeBytes: 640 * MB, modifiedAt: '2026-12-04T08:00:00Z', preselected: true },
      { id: 'c4', label: 'Figma', path: '~/Library/Caches/com.figma.Desktop', sizeBytes: 410 * MB, modifiedAt: '2026-12-03T15:00:00Z', preselected: true },
      { id: 'c5', label: 'pip', path: '~/Library/Caches/pip', sizeBytes: 1.2 * GB, modifiedAt: '2026-06-11T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'xcode',
    title: 'Xcode',
    description: t('Builds intermédiaires, anciennes archives et simulateurs inutilisés.'),
    accentColor: '#1C7CF4',
    icon: 'xcode',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'x1', label: 'DerivedData', path: '~/Library/Developer/Xcode/DerivedData', sizeBytes: 18.4 * GB, modifiedAt: '2026-11-29T20:00:00Z', preselected: true },
      { id: 'x2', label: t('Simulateurs iOS 17 (non disponibles)'), path: '~/Library/Developer/CoreSimulator/Devices', sizeBytes: 9.7 * GB, modifiedAt: '2025-03-04T10:00:00Z', preselected: true },
      { id: 'x3', label: t('Archives de 2024'), path: '~/Library/Developer/Xcode/Archives/2024', sizeBytes: 3.1 * GB, modifiedAt: '2024-10-14T10:00:00Z', preselected: false },
      { id: 'x4', label: 'Device Support iOS 16', path: '~/Library/Developer/Xcode/iOS DeviceSupport', sizeBytes: 6.2 * GB, modifiedAt: '2024-02-02T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'downloads',
    title: t('Vieux installeurs'),
    description: t('Fichiers .dmg, .pkg et .zip de plus de 30 jours dans Téléchargements.'),
    accentColor: '#F59E0B',
    icon: 'downloads',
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
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'l1', label: t('Logs utilisateur'), path: '~/Library/Logs', sizeBytes: 820 * MB, modifiedAt: '2026-12-04T08:00:00Z', preselected: true },
      { id: 'l2', label: t('Rapports de diagnostic'), path: '~/Library/Logs/DiagnosticReports', sizeBytes: 140 * MB, modifiedAt: '2026-11-21T08:00:00Z', preselected: true },
    ],
  },
  {
    id: 'brew',
    title: 'Homebrew',
    description: t('Anciennes versions et téléchargements gardés en cache (brew cleanup).'),
    accentColor: '#FBB040',
    icon: 'brew',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'b1', label: t('Cache des téléchargements'), path: '~/Library/Caches/Homebrew', sizeBytes: 2.3 * GB, modifiedAt: '2026-11-30T10:00:00Z', preselected: true },
    ],
  },
  {
    id: 'trash',
    title: t('Corbeille'),
    description: t('Vider la Corbeille est définitif : ces fichiers ne pourront pas être récupérés.'),
    accentColor: '#EF4444',
    icon: 'trash',
    permanent: true,
    needsAdmin: false,
    items: [
      { id: 't1', label: plural(214, '{n} élément', '{n} éléments'), path: '~/.Trash', sizeBytes: 4.6 * GB, modifiedAt: '2026-12-01T10:00:00Z', preselected: false },
    ],
  },
  {
    id: 'large',
    title: t('Gros fichiers'),
    description: t('Fichiers de plus de 1 Go dans votre dossier. À vérifier un par un.'),
    accentColor: '#14B8A6',
    icon: 'large',
    permanent: false,
    needsAdmin: false,
    items: [
      { id: 'g1', label: 'montage_final_v3.mov', path: '~/Movies/montage_final_v3.mov', sizeBytes: 24.1 * GB, modifiedAt: '2023-08-09T10:00:00Z', preselected: false },
      { id: 'g2', label: 'ubuntu-24.04-desktop-arm64.iso', path: '~/Downloads/ubuntu-24.04-desktop-arm64.iso', sizeBytes: 6.1 * GB, modifiedAt: '2024-06-02T10:00:00Z', preselected: false },
      { id: 'g3', label: t('Sauvegarde iPhone'), path: '~/Library/Application Support/MobileSync/Backup', sizeBytes: 38.5 * GB, modifiedAt: '2025-04-30T10:00:00Z', preselected: false },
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
