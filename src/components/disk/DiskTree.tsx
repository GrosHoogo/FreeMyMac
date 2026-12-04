// Arborescence du disque : chaque ligne montre la place prise par rapport à son
// dossier parent. Clavier : ↑↓ se déplacer, → déplier, ← replier, Espace choisir,
// Entrée ouvrir le dossier (ou le montrer dans le Finder pour un fichier).

import { motion } from 'framer-motion'
import {
  AppWindow,
  Check,
  ChevronRight,
  Code,
  Ellipsis,
  File,
  FileArchive,
  FileImage,
  FileText,
  Film,
  Folder,
  FolderLock,
  FolderOpen,
  Lock,
  Music,
  Package,
} from 'lucide-react'
import type { KeyboardEvent } from 'react'
import type { DiskEntry } from '../../bindings/DiskEntry'
import { api } from '../../lib/api'
import { formatBytes, formatRelative } from '../../lib/format'
import { useDisk } from '../../store/disk'

const EXT: [RegExp, typeof File][] = [
  [/\.(mov|mp4|m4v|mkv|avi|webm|braw|mxf)$/i, Film],
  [/\.(zip|dmg|iso|pkg|xip|tar|gz|tgz|7z|rar|ipsw)$/i, FileArchive],
  [/\.(png|jpe?g|heic|gif|psd|tiff?|raw|cr2|nef|dng)$/i, FileImage],
  [/\.(mp3|wav|aiff?|flac|m4a|logicx)$/i, Music],
  [/\.(pdf|docx?|pages|txt|md|key|pptx?|xlsx?|numbers)$/i, FileText],
  [/\.(js|ts|rs|py|swift|json|db|sqlite|o|a|dylib)$/i, Code],
]

function EntryIcon({ e }: { e: DiskEntry }) {
  const cls = 'shrink-0 text-white/70'
  if (e.kind === 'others') return <Ellipsis size={20} className={cls} />
  if (e.kind === 'folder') return e.unreadable && e.sizeBytes === 0 ? <FolderLock size={20} className="shrink-0 text-amber-300/80" /> : <Folder size={20} className="shrink-0 text-sky-300/90" />
  if (e.kind === 'package') return e.name.toLowerCase().endsWith('.app') ? <AppWindow size={20} className={cls} /> : <Package size={20} className={cls} />
  const Icon = EXT.find(([re]) => re.test(e.name))?.[1] ?? File
  return <Icon size={20} className={cls} />
}

function meta(e: DiskEntry): string {
  if (e.unreadable && e.sizeBytes === 0) return 'Verrouillé par macOS · accordez l’accès complet au disque'
  const parts: string[] = []
  if (e.kind !== 'file') parts.push(`${e.items.toLocaleString('fr-FR')} fichier${e.items > 1 ? 's' : ''}`)
  if (e.modifiedAt) parts.push(`modifié ${formatRelative(e.modifiedAt)}`)
  if (e.unreadable) parts.push('mesure partielle')
  return parts.join(' · ')
}

function Row({ e, depth, parentSize }: { e: DiskEntry; depth: number; parentSize: number }) {
  const expanded = useDisk((s) => s.expanded.has(e.path))
  const own = useDisk((s) => s.selection.has(e.path))
  // Déjà inclus parce qu'un dossier parent est choisi.
  const inherited = useDisk((s) => [...s.selection.keys()].some((p) => e.path.startsWith(`${p}/`)))
  const selected = own || inherited
  const { toggleExpand, toggleSelect, setFocus } = useDisk.getState()
  const selectable = e.protection == null && !inherited
  const pct = parentSize > 0 ? Math.max(0.5, (e.sizeBytes / parentSize) * 100) : 0

  const onKeyDown = (ev: KeyboardEvent) => {
    if (ev.key === 'ArrowRight' && e.hasChildren && !expanded) toggleExpand(e.path)
    else if (ev.key === 'ArrowLeft' && expanded) toggleExpand(e.path)
    else if (ev.key === ' ' && selectable) toggleSelect(e)
    else if (ev.key === 'Enter') {
      if (e.hasChildren) setFocus(e.path)
      else if (e.kind !== 'others') api.revealInFinder(e.path)
    } else return
    ev.preventDefault()
  }

  return (
    <div
      role="treeitem"
      aria-level={depth + 1}
      aria-expanded={e.hasChildren ? expanded : undefined}
      aria-selected={selected}
      aria-label={`${e.name}, ${formatBytes(e.sizeBytes)}`}
      tabIndex={0}
      data-focusable
      onKeyDown={onKeyDown}
      onClick={() => (e.hasChildren ? toggleExpand(e.path) : selectable && toggleSelect(e))}
      onDoubleClick={() => e.hasChildren && setFocus(e.path)}
      className={`group flex h-[60px] cursor-default scroll-my-32 items-center gap-3 rounded-2xl pr-3 outline-none transition-colors hover:bg-white/[0.06] focus-visible:bg-white/[0.1] focus-visible:ring-2 focus-visible:ring-white/50 ${
        selected ? 'bg-white/[0.08]' : ''
      }`}
      style={{ paddingLeft: 12 + depth * 26 }}
    >
      <span className="grid size-5 shrink-0 place-items-center text-white/50">
        {e.hasChildren && (
          <motion.span animate={{ rotate: expanded ? 90 : 0 }} transition={{ duration: 0.15 }}>
            <ChevronRight size={16} />
          </motion.span>
        )}
      </span>
      <span
        role="checkbox"
        aria-checked={selected}
        aria-disabled={!selectable}
        aria-label={`Choisir ${e.name}`}
        title={inherited ? 'Inclus avec le dossier parent choisi' : (e.protection ?? 'Choisir pour la Corbeille')}
        onClick={(ev) => {
          ev.stopPropagation()
          if (selectable) toggleSelect(e)
        }}
        className={`grid size-[22px] shrink-0 place-items-center rounded-md border transition-colors ${
          inherited ? 'border-white/40 bg-white/40 text-black' : !selectable ? 'border-white/10 text-white/30' : selected ? 'border-white bg-white text-black' : 'border-white/30 hover:border-white/60'
        }`}
      >
        {selected ? <Check size={14} strokeWidth={3} /> : !selectable ? <Lock size={11} /> : null}
      </span>
      <EntryIcon e={e} />
      <div className="min-w-0 flex-1">
        <div className="truncate text-[16px] font-medium text-white">{e.name}</div>
        <div className="truncate text-[12.5px] text-white/40" title={e.protection ?? undefined}>
          {e.protection && e.kind !== 'others' ? `Protégé : ${e.protection}` : meta(e)}
        </div>
      </div>
      <div className="hidden h-1.5 w-44 shrink-0 overflow-hidden rounded-full bg-white/10 md:block">
        <motion.div
          className="h-full rounded-full bg-gradient-to-r from-sky-300 to-white"
          initial={{ width: 0 }}
          animate={{ width: `${pct}%` }}
          transition={{ duration: 0.4, ease: 'easeOut' }}
        />
      </div>
      <span className="w-24 shrink-0 text-right text-[15px] font-semibold tabular-nums text-white/90">
        {formatBytes(e.sizeBytes)}
      </span>
      <button
        type="button"
        tabIndex={-1}
        title="Afficher dans le Finder"
        aria-label={`Afficher ${e.name} dans le Finder`}
        disabled={e.kind === 'others'}
        onClick={(ev) => {
          ev.stopPropagation()
          api.revealInFinder(e.path)
        }}
        className="grid size-9 shrink-0 place-items-center rounded-lg text-white/50 opacity-0 transition hover:bg-white/10 hover:text-white group-hover:opacity-100 group-focus-visible:opacity-100 disabled:invisible"
      >
        <FolderOpen size={17} />
      </button>
    </div>
  )
}

/** Un niveau de l'arbre (chargé à la demande), puis ses sous-niveaux dépliés. */
export function TreeLevel({ path, depth, parentSize }: { path: string; depth: number; parentSize: number }) {
  const list = useDisk((s) => s.children[path])
  const expanded = useDisk((s) => s.expanded)
  if (list === undefined || list === 'loading') {
    return (
      <div className="py-3 text-sm text-white/40" style={{ paddingLeft: 12 + depth * 26 + 32 }}>
        Chargement…
      </div>
    )
  }
  if (list.length === 0) {
    return (
      <div className="py-3 text-sm text-white/40" style={{ paddingLeft: 12 + depth * 26 + 32 }}>
        Vide, ou trop petit pour être détaillé.
      </div>
    )
  }
  return (
    <>
      {list.map((e) => (
        <div key={e.path} role="none">
          <Row e={e} depth={depth} parentSize={parentSize} />
          {expanded.has(e.path) && e.hasChildren && (
            <div role="group">
              <TreeLevel path={e.path} depth={depth + 1} parentSize={e.sizeBytes} />
            </div>
          )}
        </div>
      ))}
    </>
  )
}
