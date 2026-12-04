// État de l'écran « Disque » : analyse, arbre chargé à la demande, sélection.

import { create } from 'zustand'
import type { DiskEntry } from '../bindings/DiskEntry'
import type { DiskScanProgress } from '../bindings/DiskScanProgress'
import type { DiskSummary } from '../bindings/DiskSummary'
import { api, onDiskDone, onDiskProgress } from '../lib/api'

type DiskState = {
  ready: boolean
  summary: DiskSummary | null
  progress: DiskScanProgress | null
  scanning: boolean
  error: string | null
  /** Dossier affiché à la racine de l'explorateur. */
  focus: string
  children: Record<string, DiskEntry[] | 'loading'>
  expanded: Set<string>
  /** Chemin → taille, pour le total de la sélection. */
  selection: Map<string, number>

  init: () => Promise<void>
  scan: () => Promise<void>
  cancel: () => void
  load: (path: string) => Promise<void>
  setFocus: (path: string) => void
  toggleExpand: (path: string) => void
  toggleSelect: (e: DiskEntry) => void
  clearSelection: () => void
  /** Après une mise à la Corbeille réelle : retire les éléments sans réanalyser. */
  forget: (paths: string[]) => Promise<void>
}

let listening = false

export const useDisk = create<DiskState>((set, get) => ({
  ready: false,
  summary: null,
  progress: null,
  scanning: false,
  error: null,
  focus: '/',
  children: {},
  expanded: new Set(),
  selection: new Map(),

  init: async () => {
    if (!listening) {
      listening = true
      await onDiskProgress((progress) => set({ progress, scanning: true }))
      await onDiskDone((summary) =>
        set({ summary, scanning: false, progress: null, children: {}, expanded: new Set(), selection: new Map() }),
      )
    }
    const [summary, progress] = await Promise.all([api.diskSummary(), api.diskScanProgress()])
    set({ summary, progress, scanning: progress != null, ready: true })
  },
  scan: async () => {
    set({ scanning: true, error: null, progress: { files: 0, bytes: 0, current: null } })
    try {
      await api.diskScanStart()
    } catch (e) {
      set({ scanning: false, error: String(e) })
    }
  },
  cancel: () => {
    api.diskScanCancel()
  },
  load: async (path) => {
    const cur = get().children[path]
    if (cur) return
    set((s) => ({ children: { ...s.children, [path]: 'loading' } }))
    try {
      const list = await api.diskChildren(path)
      set((s) => ({ children: { ...s.children, [path]: list } }))
    } catch (e) {
      set((s) => {
        const children = { ...s.children }
        delete children[path]
        return { children, error: String(e) }
      })
    }
  },
  setFocus: (focus) => {
    set({ focus })
    get().load(focus)
  },
  toggleExpand: (path) => {
    const expanded = new Set(get().expanded)
    if (expanded.has(path)) expanded.delete(path)
    else {
      expanded.add(path)
      get().load(path)
    }
    set({ expanded })
  },
  toggleSelect: (e) => {
    const selection = new Map(get().selection)
    if (selection.has(e.path)) selection.delete(e.path)
    else selection.set(e.path, e.sizeBytes)
    set({ selection })
  },
  clearSelection: () => set({ selection: new Map() }),
  forget: async (paths) => {
    if (paths.length === 0) return
    const summary = await api.diskForget(paths)
    // Les listes ont changé : on recharge ce qui est affiché.
    const { focus, expanded } = get()
    set({ summary, children: {}, selection: new Map() })
    await Promise.all([focus, ...expanded].map((p) => get().load(p)))
  },
}))

/** Total sélectionné, sans compter deux fois un élément dont le dossier parent est choisi. */
export function selectionTotal(selection: Map<string, number>): number {
  const paths = [...selection.keys()]
  return paths
    .filter((p) => !paths.some((o) => o !== p && p.startsWith(`${o}/`)))
    .reduce((s, p) => s + (selection.get(p) ?? 0), 0)
}
