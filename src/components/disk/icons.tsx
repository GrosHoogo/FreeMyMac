// Icônes de l'écran Disque : une tuile colorée par catégorie, par dossier connu
// de macOS et par type de fichier ; les apps reprennent leur vraie icône (inventaire).

import {
  AppWindow,
  Apple,
  Archive,
  Box,
  Cloud,
  Code,
  Cpu,
  Database,
  Download,
  Ellipsis,
  File,
  FileArchive,
  FileImage,
  FileText,
  Film,
  Folder,
  FolderLock,
  Gamepad2,
  HardDrive,
  Hammer,
  Image,
  Layers,
  Library,
  type LucideIcon,
  Mail,
  Monitor,
  Music,
  Package,
  ScrollText,
  Settings,
  ShieldCheck,
  Terminal,
  Trash2,
  User,
  Users,
} from 'lucide-react'
import type { DiskEntry } from '../../bindings/DiskEntry'
import { iconUrl } from '../../lib/api'
import { useApp } from '../../store/app'

export const CATEGORY_ICON: Record<string, LucideIcon> = {
  applications: AppWindow,
  documents: FileText,
  downloads: Download,
  desktop: Monitor,
  photos: Image,
  movies: Film,
  music: Music,
  icloud: Cloud,
  mail: Mail,
  developer: Hammer,
  library: Library,
  other_home: User,
  other_users: Users,
  macos: Apple,
  system: Cpu,
  hidden_volumes: Layers,
  unmeasured: ShieldCheck,
}

/** Vrai si la couleur (#RRGGBB) est claire : on dessine alors le pictogramme en sombre. */
function isLight(hex: string) {
  const n = Number.parseInt(hex.slice(1, 7), 16)
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255]
  return 0.299 * r + 0.587 * g + 0.114 * b > 175
}

/** Tuile façon Réglages › Stockage : carré arrondi plein, pictogramme blanc (ou sombre). */
export function Tile({ Icon, color, size = 36 }: { Icon: LucideIcon; color: string; size?: number }) {
  return (
    <span
      className="grid shrink-0 place-items-center rounded-[28%]"
      style={{
        width: size,
        height: size,
        background: `linear-gradient(160deg, color-mix(in srgb, ${color} 80%, white), ${color} 45%, color-mix(in srgb, ${color} 75%, black))`,
        boxShadow: '0 1px 2px rgb(0 0 0 / 0.35), inset 0 1px 0 rgb(255 255 255 / 0.25)',
      }}
    >
      <Icon size={Math.round(size * 0.55)} className={isLight(color) ? 'text-black/70' : 'text-white'} strokeWidth={2.1} />
    </span>
  )
}

// Dossiers connus de macOS, par nom (insensible à la casse).
const FOLDERS: Record<string, [LucideIcon, string]> = {
  applications: [AppWindow, '#5AC8FA'],
  documents: [FileText, '#FF9F43'],
  downloads: [Download, '#FECA57'],
  desktop: [Monitor, '#F8E16C'],
  pictures: [Image, '#FFD32A'],
  movies: [Film, '#C56CF0'],
  music: [Music, '#FF6B81'],
  library: [Library, '#A4B0BE'],
  users: [Users, '#9AA5B1'],
  system: [Apple, '#DFE4EA'],
  private: [Cpu, '#8395A7'],
  developer: [Hammer, '#2ED573'],
  'mobile documents': [Cloud, '#48DBFB'],
  mail: [Mail, '#54A0FF'],
  messages: [Mail, '#54A0FF'],
  caches: [Archive, '#A4B0BE'],
  logs: [ScrollText, '#A4B0BE'],
  containers: [Box, '#A4B0BE'],
  'group containers': [Box, '#A4B0BE'],
  'application support': [Settings, '#A4B0BE'],
  preferences: [Settings, '#A4B0BE'],
  '.trash': [Trash2, '#A4B0BE'],
  steam: [Gamepad2, '#66C0F4'],
  opt: [Terminal, '#2ED573'],
  homebrew: [Terminal, '#F9D094'],
  usr: [Terminal, '#8395A7'],
  bin: [Terminal, '#8395A7'],
  sbin: [Terminal, '#8395A7'],
  var: [Database, '#8395A7'],
  volumes: [HardDrive, '#8395A7'],
  node_modules: [Code, '#2ED573'],
  deriveddata: [Hammer, '#2ED573'],
  coresimulator: [Hammer, '#2ED573'],
}

const FILES: [RegExp, LucideIcon, string][] = [
  [/\.(mov|mp4|m4v|mkv|avi|webm|braw|mxf)$/i, Film, '#C56CF0'],
  [/\.(zip|dmg|iso|pkg|xip|tar|gz|tgz|7z|rar|ipsw)$/i, FileArchive, '#FECA57'],
  [/\.(png|jpe?g|heic|gif|psd|tiff?|raw|cr2|nef|dng|svg|webp)$/i, FileImage, '#FFD32A'],
  [/\.(mp3|wav|aiff?|flac|m4a|logicx)$/i, Music, '#FF6B81'],
  [/\.(pdf|docx?|pages|txt|md|key|pptx?|xlsx?|numbers|csv)$/i, FileText, '#FF9F43'],
  [/\.(js|ts|tsx|rs|py|swift|json|o|a|dylib|so|jar|wasm)$/i, Code, '#2ED573'],
  [/\.(db|sqlite\d?|realm|store)$/i, Database, '#54A0FF'],
  [/\.(log)$/i, ScrollText, '#A4B0BE'],
]

function folderStyle(e: DiskEntry): [LucideIcon, string] {
  if (e.unreadable && e.sizeBytes === 0) return [FolderLock, '#FBBF24']
  const name = e.name.toLowerCase()
  if (e.path.split('/').length === 3 && e.path.startsWith('/Users/')) return [User, '#5AC8FA']
  return FOLDERS[name] ?? [Folder, '#64B5F6']
}

function AppIcon({ e }: { e: DiskEntry }) {
  const icon = useApp((s) => s.apps.find((a) => a.path === e.path)?.icon ?? null)
  if (!icon) return <Tile Icon={AppWindow} color="#5AC8FA" />
  return <img src={iconUrl(icon)} alt="" className="size-9 shrink-0 object-contain" draggable={false} />
}

export function EntryIcon({ e }: { e: DiskEntry }) {
  if (e.kind === 'others') return <Tile Icon={Ellipsis} color="#A4B0BE" />
  if (e.kind === 'folder') {
    const [Icon, color] = folderStyle(e)
    return <Tile Icon={Icon} color={color} />
  }
  if (e.kind === 'package') {
    if (e.name.toLowerCase().endsWith('.app')) return <AppIcon e={e} />
    if (/\.photoslibrary$/i.test(e.name)) return <Tile Icon={Image} color="#FFD32A" />
    return <Tile Icon={Package} color="#A29BFE" />
  }
  const [, Icon, color] = FILES.find(([re]) => re.test(e.name)) ?? [null, File, '#C8D6E5']
  return <Tile Icon={Icon} color={color} />
}
