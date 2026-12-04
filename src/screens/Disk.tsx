// Écran « Disque » : vue d'ensemble façon Réglages › Stockage, puis explorateur
// de tout le Mac, dossier par dossier, du plus gros au plus petit.

import { AnimatePresence, motion } from 'framer-motion'
import { ChevronRight, CircleStop, HardDrive, Lock, RefreshCw, ScanSearch, ShieldCheck, Trash2, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { DiskSummary } from '../bindings/DiskSummary'
import { TrashSheet } from '../components/disk/TrashSheet'
import { TreeLevel } from '../components/disk/DiskTree'
import { CATEGORY_ICON, Tile } from '../components/disk/icons'
import { Button } from '../components/ui'
import { formatBytes, formatRelative } from '../lib/format'
import { useApp } from '../store/app'
import { selectionTotal, useDisk } from '../store/disk'

function AccessBanner() {
  const fda = useApp((s) => s.status.fullDiskAccess)
  const openAccess = useApp((s) => s.openAccess)
  if (fda) return null
  return (
    <div className="mt-8 flex items-center gap-6 rounded-3xl border border-amber-300/20 bg-amber-400/[0.08] p-6 backdrop-blur-xl">
      <Lock size={28} className="shrink-0 text-amber-300" />
      <div className="flex-1 text-[15px] leading-relaxed text-amber-50/80">
        <b className="text-amber-100">Accès complet au disque non accordé.</b> Documents, Bureau, Téléchargements, iCloud
        et les données des apps restent verrouillés : macOS ne laisse pas BroomMyMac les lire. Activez-le dans
        Réglages Système : BroomMyMac détecte l’autorisation et lance l’analyse tout seul.
      </div>
      <Button variant="primary" onClick={openAccess}>Autoriser…</Button>
    </div>
  )
}

function StorageBar({ summary, onPick }: { summary: DiskSummary; onPick: (path: string) => void }) {
  const setAccent = useApp((s) => s.setAccent)
  const total = summary.totalBytes || summary.usedBytes || 1
  return (
    <section className="mt-10 rounded-3xl border border-white/10 bg-white/[0.05] p-7 backdrop-blur-xl">
      <div className="flex items-baseline justify-between">
        <span className="text-2xl font-semibold text-white">Macintosh HD</span>
        <span className="text-lg text-white/60">
          <b className="text-white">{formatBytes(summary.usedBytes)}</b> utilisés sur {formatBytes(summary.totalBytes)} ·{' '}
          {formatBytes(summary.totalBytes - summary.usedBytes)} libres
        </span>
      </div>
      <div className="mt-5 flex h-9 w-full overflow-hidden rounded-xl bg-white/10" role="img" aria-label="Répartition de l'espace disque">
        {summary.categories.map((c, i) => (
          <motion.button
            key={c.id}
            type="button"
            tabIndex={-1}
            title={`${c.label} : ${formatBytes(c.sizeBytes)}`}
            disabled={!c.path}
            onClick={() => c.path && onPick(c.path)}
            onMouseEnter={() => setAccent(c.color)}
            initial={{ width: 0 }}
            animate={{ width: `${(c.sizeBytes / total) * 100}%` }}
            transition={{ duration: 0.7, delay: i * 0.03, ease: [0.2, 0.8, 0.2, 1] }}
            className="h-full border-r border-black/30 outline-none transition-[filter] last:border-r-0 hover:brightness-125 disabled:cursor-default"
            style={{
              background: c.color,
            }}
          />
        ))}
      </div>
      <div className="mt-4 flex flex-wrap gap-x-5 gap-y-2">
        {summary.categories.map((c) => (
          <span key={c.id} className="flex items-center gap-2 text-sm text-white/65">
            <span className="size-2.5 rounded-full" style={{ background: c.color }} /> {c.label}
          </span>
        ))}
      </div>
    </section>
  )
}

function Categories({ summary, onPick }: { summary: DiskSummary; onPick: (path: string) => void }) {
  const setAccent = useApp((s) => s.setAccent)
  const max = Math.max(...summary.categories.map((c) => c.sizeBytes), 1)
  return (
    <section className="mt-6 overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] backdrop-blur-xl">
      {summary.categories.map((c) => (
        <button
          key={c.id}
          type="button"
          data-focusable
          disabled={!c.path}
          onClick={() => c.path && onPick(c.path)}
          onFocus={() => setAccent(c.color)}
          onMouseEnter={() => setAccent(c.color)}
          className="flex w-full items-center gap-5 border-b border-white/5 px-7 py-4 text-left outline-none transition-colors last:border-b-0 hover:bg-white/[0.05] focus-visible:bg-white/[0.1] disabled:cursor-default disabled:hover:bg-transparent"
        >
          <Tile Icon={CATEGORY_ICON[c.id] ?? HardDrive} color={c.color} size={44} />
          <span className="min-w-0 flex-1">
            <span className="block text-[17px] font-semibold text-white">{c.label}</span>
            <span className="block truncate text-sm text-white/45">{c.description}</span>
          </span>
          <span className="hidden h-1.5 w-40 overflow-hidden rounded-full bg-white/10 lg:block">
            <span className="block h-full rounded-full" style={{ width: `${(c.sizeBytes / max) * 100}%`, background: c.color }} />
          </span>
          <span className="w-28 text-right text-lg font-semibold tabular-nums text-white/90">{formatBytes(c.sizeBytes)}</span>
          <ChevronRight size={18} className={c.path ? 'text-white/40' : 'invisible'} />
        </button>
      ))}
    </section>
  )
}

function Breadcrumb() {
  const focus = useDisk((s) => s.focus)
  const setFocus = useDisk((s) => s.setFocus)
  const parts = focus.split('/').filter(Boolean)
  const crumbs = [{ label: 'Macintosh HD', path: '/' }, ...parts.map((p, i) => ({ label: p, path: `/${parts.slice(0, i + 1).join('/')}` }))]
  return (
    <nav aria-label="Emplacement" className="flex flex-wrap items-center gap-1 text-[15px]">
      {crumbs.map((c, i) => (
        <span key={c.path} className="flex items-center gap-1">
          {i > 0 && <ChevronRight size={15} className="text-white/30" />}
          <button
            type="button"
            data-focusable
            onClick={() => setFocus(c.path)}
            className={`rounded-lg px-2 py-1 outline-none transition-colors hover:bg-white/10 focus-visible:ring-2 focus-visible:ring-white/50 ${
              i === crumbs.length - 1 ? 'font-semibold text-white' : 'text-white/55'
            }`}
          >
            {c.label}
          </button>
        </span>
      ))}
    </nav>
  )
}

function Explorer({ summary }: { summary: DiskSummary }) {
  const focus = useDisk((s) => s.focus)
  const list = useDisk((s) => s.children[focus])
  // Taille du dossier affiché : somme de ses éléments (la racine = tout ce qui a été mesuré).
  const focusSize = Array.isArray(list) ? list.reduce((s, e) => s + e.sizeBytes, 0) : summary.scannedBytes
  return (
    <section className="mt-6 rounded-3xl border border-white/10 bg-white/[0.05] p-5 backdrop-blur-xl">
      <div className="flex items-center justify-between gap-4 px-2 pb-3">
        <Breadcrumb />
        <span className="text-white/50">{formatBytes(focusSize)}</span>
      </div>
      <div role="tree" aria-label="Contenu du disque">
        <TreeLevel path={focus} depth={0} parentSize={focusSize} />
      </div>
      <p className="px-3 pt-3 text-xs text-white/35">
        ↑↓ se déplacer · → déplier · ← replier · Espace choisir · Entrée ouvrir · double-clic pour entrer dans un dossier
      </p>
    </section>
  )
}

function ScanProgressView() {
  const p = useDisk((s) => s.progress)
  const cancel = useDisk((s) => s.cancel)
  return (
    <div className="mt-12 max-w-3xl">
      <p className="text-[64px] font-bold leading-none tracking-tight text-white tabular-nums">{formatBytes(p?.bytes ?? 0)}</p>
      <p className="mt-3 text-xl text-white/60">
        mesurés dans <b className="text-white">{(p?.files ?? 0).toLocaleString('fr-FR')}</b> fichiers
      </p>
      <div className="mt-6 h-2 w-full overflow-hidden rounded-full bg-white/10">
        <motion.div
          className="h-full w-1/3 rounded-full bg-white/80"
          animate={{ x: ['-100%', '300%'] }}
          transition={{ repeat: Infinity, duration: 1.6, ease: 'easeInOut' }}
        />
      </div>
      <p className="mt-4 h-5 truncate font-mono text-xs text-white/35">{p?.current ?? ''}</p>
      <div className="mt-8 flex items-center gap-4">
        <Button icon={<CircleStop size={18} />} onClick={cancel}>Arrêter</Button>
        <span className="text-white/45">Lecture seule : rien n’est modifié pendant l’analyse.</span>
      </div>
    </div>
  )
}

function SelectionBar({ onTrash }: { onTrash: () => void }) {
  const selection = useDisk((s) => s.selection)
  const clear = useDisk((s) => s.clearSelection)
  return (
    <AnimatePresence>
      {selection.size > 0 && (
        <motion.div
          initial={{ y: 120, opacity: 0 }}
          animate={{ y: 0, opacity: 1 }}
          exit={{ y: 120, opacity: 0 }}
          transition={{ type: 'spring', stiffness: 300, damping: 30 }}
          className="fixed inset-x-0 bottom-8 z-40 flex justify-center"
        >
          <div className="flex items-center gap-4 rounded-full border border-white/10 bg-[#1b1b23]/80 py-2 pl-7 pr-2 shadow-[0_30px_60px_-15px_rgba(0,0,0,0.9)] backdrop-blur-2xl">
            <span className="text-[16px] text-white">
              <b>{selection.size}</b> élément{selection.size > 1 ? 's' : ''} · {formatBytes(selectionTotal(selection))}
            </span>
            <Button variant="ghost" icon={<X size={16} />} onClick={clear}>Vider</Button>
            <Button variant="primary" icon={<Trash2 size={16} />} className="rounded-full" onClick={onTrash}>
              Mettre à la Corbeille…
            </Button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}

export function Disk() {
  const { ready, summary, scanning, error, init, scan, setFocus } = useDisk()
  const selection = useDisk((s) => s.selection)
  const [trashing, setTrashing] = useState<string[] | null>(null)
  const explorerRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    init()
  }, [init])

  // Après une analyse, on charge le dossier affiché.
  useEffect(() => {
    if (summary) useDisk.getState().load(useDisk.getState().focus)
  }, [summary])

  const pick = (path: string) => {
    setFocus(path)
    requestAnimationFrame(() => explorerRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' }))
  }

  return (
    // Marge du bas réservée à la barre de sélection seulement quand elle est affichée.
    <div className={`px-16 pt-32 transition-[padding] ${selection.size > 0 ? 'pb-36' : 'pb-12'}`}>
      <div className="flex items-end justify-between gap-8">
        <div>
          <h1 className="text-6xl font-bold tracking-tight text-white">Disque</h1>
          <p className="mt-2 text-lg text-white/55">
            {summary
              ? `${summary.files.toLocaleString('fr-FR')} fichiers analysés ${formatRelative(summary.finishedAt)} en ${Math.round(summary.durationMs / 1000)} s${
                  summary.unreadableDirs ? ` · ${summary.unreadableDirs} dossiers non lisibles` : ''
                }${summary.cancelled ? ' · analyse interrompue' : ''}`
              : 'Tout ce qui prend de la place sur le Mac, du plus gros au plus petit.'}
          </p>
        </div>
        {summary && !scanning && (
          <Button icon={<RefreshCw size={16} />} onClick={scan}>Réanalyser</Button>
        )}
      </div>

      <AccessBanner />
      {error && <p className="mt-6 text-red-300">Erreur : {error}</p>}

      {!ready ? null : scanning ? (
        <ScanProgressView />
      ) : !summary ? (
        <div className="mt-10 flex items-center gap-10 rounded-[32px] border border-white/10 bg-white/[0.05] p-10 backdrop-blur-xl">
          <div className="grid size-28 shrink-0 place-items-center rounded-[28px] bg-gradient-to-br from-sky-400 to-indigo-600 shadow-2xl">
            <HardDrive size={56} className="text-white" />
          </div>
          <div className="flex-1">
            <p className="text-3xl font-semibold text-white">Analyser tout le Mac</p>
            <p className="mt-2 max-w-2xl text-lg leading-relaxed text-white/60">
              BroomMyMac mesure chaque dossier, puis vous montre où part la place. Rien n’est modifié : vous choisissez
              ensuite quoi mettre à la Corbeille, avec un aperçu avant chaque action.
            </p>
            <p className="mt-3 flex items-center gap-2 text-sm text-white/40">
              <ShieldCheck size={16} /> macOS, iCloud Drive, Mail et Messages restent protégés.
            </p>
          </div>
          <Button variant="primary" size="lg" icon={<ScanSearch size={20} />} onClick={scan} data-autofocus>
            Analyser le disque
          </Button>
        </div>
      ) : (
        <>
          <StorageBar summary={summary} onPick={pick} />
          <Categories summary={summary} onPick={pick} />
          <div ref={explorerRef} className="scroll-mt-28">
            <Explorer summary={summary} />
          </div>
        </>
      )}

      {!scanning && <SelectionBar onTrash={() => setTrashing(selection.size ? [...selection.keys()] : null)} />}
      <AnimatePresence>{trashing && <TrashSheet paths={trashing} onClose={() => setTrashing(null)} />}</AnimatePresence>
    </div>
  )
}
