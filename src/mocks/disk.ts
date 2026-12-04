// Disque fictif pour travailler l'explorateur dans un navigateur (`npm run dev`).

import type { DiskEntry } from '../bindings/DiskEntry'
import type { DiskSummary } from '../bindings/DiskSummary'
import { t } from '../i18n'

type M = [name: string, size: number | M[], kind?: DiskEntry['kind']]
const G = 1e9
const MB = 1e6

const TREE: M = ['/', [
  ['Users', [
    ['demo', [
      ['Documents', [
        ['Projets', [
          ['film-fin-etudes', [['rushes', 18 * G], ['export-final.mov', 6.2 * G, 'file']]],
          ['site-web', [['node_modules', 1.4 * G], ['3,412 small files', 90 * MB, 'others']]],
        ]],
        ['Cours', 4.1 * G],
        ['Thesis.pdf', 12 * MB, 'file'],
        ['812 small files', 380 * MB, 'others'],
      ]],
      ['Downloads', [
        ['Xcode_16.xip', 7.9 * G, 'file'],
        ['ubuntu-24.04.iso', 6.1 * G, 'file'],
        ['Install Spotify.dmg', 210 * MB, 'file'],
      ]],
      ['Library', [
        ['Developer', [['Xcode', [['DerivedData', 9.4 * G], ['iOS DeviceSupport', 6.8 * G]]], ['CoreSimulator', 11.2 * G]]],
        ['Caches', [['com.spotify.client', 2.3 * G], ['Google', 1.1 * G]]],
        ['Application Support', [['Steam', 31 * G], ['Discord', 900 * MB]]],
        ['Mobile Documents', 1.4 * G],
      ]],
      ['Movies', [['Vacation 2025.mp4', 3.8 * G, 'file']]],
      ['Pictures', [['Photos Library.photoslibrary', 6.7 * G, 'package']]],
      ['.cargo', 2.4 * G],
    ]],
  ]],
  ['Applications', [
    ['Xcode.app', 4 * G, 'package'],
    ['PyCharm.app', 3.4 * G, 'package'],
    ['Docker.app', 2.2 * G, 'package'],
  ]],
  ['System', 19.2 * G],
  ['private', [['var', [['vm', 8 * G], ['folders', 3.6 * G]]]]],
  ['Library', 10.3 * G],
  ['opt', [['homebrew', 10.9 * G]]],
]]

type Node = { name: string; kind: DiskEntry['kind']; size: number; children: Node[] }
function build([name, v, kind]: M): Node {
  if (Array.isArray(v)) {
    const children = v.map(build).sort((a, b) => b.size - a.size)
    return { name, kind: kind ?? 'folder', size: children.reduce((s, c) => s + c.size, 0), children }
  }
  return { name, kind: kind ?? 'folder', size: v, children: [] }
}
let root = build(TREE)

const PROTECTED = ['/System', '/private/var/vm', '/Users/demo/Library/Mobile Documents']
const join = (p: string, n: string) => (p === '/' ? `/${n}` : `${p}/${n}`)

function find(path: string): Node | null {
  let n: Node | undefined = root
  for (const part of path.split('/').filter(Boolean)) n = n?.children.find((c) => c.name === part && c.kind !== 'others')
  return n ?? null
}

export function mockDiskChildren(path: string): DiskEntry[] {
  const n = find(path)
  if (!n) throw t('élément introuvable dans l’analyse')
  return n.children.map((c) => {
    const p = c.kind === 'others' ? `${path}#petits` : join(path, c.name)
    const isProtected = c.kind === 'others' || PROTECTED.some((x) => p === x || p.startsWith(`${x}/`)) || ['/', '/Users', '/Users/demo', '/Users/demo/Documents', '/Users/demo/Library', '/Applications', '/Library'].includes(p)
    return {
      path: p,
      name: c.name,
      kind: c.kind,
      sizeBytes: c.size,
      items: c.kind === 'file' ? 1 : Math.round(c.size / 4e6) + 1,
      modifiedAt: new Date(Date.now() - (c.size % 900) * 86_400_000).toISOString(),
      hasChildren: c.children.length > 0,
      unreadable: false,
      protection: isProtected ? (c.kind === 'others' ? t('regroupement de petits fichiers') : t('dossier protégé (maquette)')) : null,
    }
  })
}

export function mockDiskForget(paths: string[]) {
  for (const p of paths) {
    const parts = p.split('/').filter(Boolean)
    const name = parts.pop()
    const parent = find(`/${parts.join('/')}`)
    const idx = parent?.children.findIndex((c) => c.name === name) ?? -1
    if (!parent || idx < 0) continue
    const size = parent.children[idx].size
    parent.children.splice(idx, 1)
    // Mettre à jour les ancêtres.
    let n: Node | undefined = root
    n.size -= size
    for (const part of parts) {
      n = n?.children.find((c) => c.name === part)
      if (n) n.size -= size
    }
  }
}

export function mockDiskSize(path: string): number | null {
  return find(path)?.size ?? null
}

export function mockDiskSummary(): DiskSummary {
  const s = (p: string) => find(p)?.size ?? 0
  const h = (p: string) => s(`/Users/demo/${p}`)
  const cats: [string, string, string, string, number, string | null][] = [
    ['applications', 'Applications', t('Apps installées dans Applications'), '#FF5F57', s('/Applications'), '/Applications'],
    ['documents', 'Documents', t('Votre dossier Documents'), '#FF9F43', h('Documents'), '/Users/demo/Documents'],
    ['downloads', t('Téléchargements'), t('Votre dossier Téléchargements'), '#FECA57', h('Downloads'), '/Users/demo/Downloads'],
    ['photos', t('Photos et images'), t('Dossier Images et photothèque'), '#FFD32A', h('Pictures'), '/Users/demo/Pictures'],
    ['movies', t('Vidéos'), t('Dossier Vidéos'), '#C56CF0', h('Movies'), '/Users/demo/Movies'],
    ['icloud', 'iCloud Drive', t('Copies locales de vos fichiers iCloud (protégé)'), '#48DBFB', h('Library/Mobile Documents'), '/Users/demo/Library/Mobile Documents'],
    ['developer', t('Développement'), t('Xcode, simulateurs, Docker, Homebrew, caches npm/cargo…'), '#2ED573', h('Library/Developer') + h('.cargo') + s('/opt/homebrew'), '/Users/demo/Library/Developer'],
    ['library', t('Données des apps'), t('Bibliothèque : réglages, caches et données des apps'), '#A4B0BE', h('Library') - h('Library/Developer') - h('Library/Mobile Documents'), '/Users/demo/Library'],
    ['macos', 'macOS', t('Le système lui-même (protégé)'), '#DFE4EA', s('/System'), '/System'],
    ['system', t('Données système'), t('Mémoire virtuelle, journaux, caches système, Bibliothèque partagée…'), '#57606F', s('/private') + s('/Library'), '/private'],
    ['hidden_volumes', t('Volumes système cachés'), t('Démarrage, récupération, mémoire virtuelle et mises à jour de macOS (protégé)'), '#B8C2CC', 10.5 * G, null],
    ['unmeasured', t('Réservé par macOS'), t('Index Spotlight, historique des versions, instantanés et espace purgeable : fermés à toutes les apps'), '#5B6577', 3.5 * G, null],
  ]
  return {
    root: '/',
    totalBytes: 245.11 * G,
    usedBytes: root.size + 14 * G,
    scannedBytes: root.size,
    files: 2_040_280,
    unreadableDirs: 0,
    durationMs: 20_200,
    finishedAt: new Date().toISOString(),
    cancelled: false,
    categories: cats
      .filter((c) => c[4] > 0)
      .map(([id, label, description, color, sizeBytes, path]) => ({ id, label, description, color, sizeBytes, path })),
  }
}

export function resetMockDisk() {
  root = build(TREE)
}
