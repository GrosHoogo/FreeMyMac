// Tableau de bord de l'accueil : chiffres clés (KPI) et raccourcis vers les actions.

import { motion } from 'framer-motion'
import {
  ArrowUpRight,
  HardDrive,
  LayoutGrid,
  RefreshCw,
  Rocket,
  ScrollText,
  ShieldCheck,
  Sparkles,
  Trash2,
  Wand2,
  type LucideIcon,
} from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { JournalEntry } from '../../bindings/JournalEntry'
import type { StartupItem } from '../../types/ui'
import { api } from '../../lib/api'
import { formatBytes, formatRelative } from '../../lib/format'
import type { Suggestion } from '../../lib/insights'
import { useApp } from '../../store/app'
import { locale, plural, t } from '../../i18n'

const rise = (i: number) => ({
  initial: { opacity: 0, y: 16 },
  animate: { opacity: 1, y: 0 },
  transition: { delay: 0.05 * i, type: 'spring' as const, stiffness: 160, damping: 20 },
})

function Kpi({
  i,
  icon: Icon,
  tint,
  label,
  value,
  detail,
  meter,
}: {
  i: number
  icon: LucideIcon
  tint: string
  label: string
  value: ReactNode
  detail: ReactNode
  /** Jauge de 0 à 1 sous la valeur. */
  meter?: number
}) {
  return (
    <motion.div
      {...rise(i)}
      className="relative overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] p-6 backdrop-blur-xl"
    >
      <div className={`pointer-events-none absolute -right-10 -top-10 size-36 rounded-full bg-gradient-to-br opacity-25 blur-2xl ${tint}`} />
      <div className="flex items-center gap-2.5 text-sm font-semibold text-white/55">
        <span className={`grid size-8 place-items-center rounded-xl bg-gradient-to-br text-white shadow-lg ${tint}`}>
          <Icon size={16} strokeWidth={2.3} />
        </span>
        {label}
      </div>
      <p className="mt-5 text-[40px] font-bold leading-none tracking-tight text-white tabular-nums">{value}</p>
      {meter != null && (
        <div className="mt-4 h-1.5 overflow-hidden rounded-full bg-white/10">
          <motion.div
            initial={{ scaleX: 0 }}
            animate={{ scaleX: Math.min(1, Math.max(0, meter)) }}
            transition={{ duration: 1, delay: 0.2 + 0.05 * i, ease: [0.22, 1, 0.36, 1] }}
            className={`h-full origin-left rounded-full bg-gradient-to-r ${tint}`}
          />
        </div>
      )}
      <p className="mt-3 text-sm text-white/50">{detail}</p>
    </motion.div>
  )
}

function Shortcut({
  i,
  icon: Icon,
  tint,
  title,
  detail,
  onClick,
}: {
  i: number
  icon: LucideIcon
  tint: string
  title: string
  detail: string
  onClick: () => void
}) {
  return (
    <motion.button
      {...rise(i)}
      type="button"
      data-focusable
      onClick={onClick}
      className="group relative flex items-center gap-4 overflow-hidden rounded-3xl border border-white/10 bg-white/[0.05] p-5 text-left outline-none backdrop-blur-xl transition-[transform,background-color,border-color] duration-200 hover:border-white/20 hover:bg-white/[0.09] focus-visible:scale-[1.03] focus-visible:border-white/40 focus-visible:bg-white/[0.12] active:scale-[0.99]"
    >
      <span className={`grid size-14 shrink-0 place-items-center rounded-2xl bg-gradient-to-br text-white shadow-lg transition-transform duration-300 group-hover:scale-105 ${tint}`}>
        <Icon size={26} strokeWidth={2} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-[17px] font-semibold text-white">{title}</span>
        <span className="mt-0.5 block truncate text-sm text-white/50">{detail}</span>
      </span>
      <ArrowUpRight
        size={20}
        className="shrink-0 text-white/25 transition-[transform,color] duration-200 group-hover:-translate-y-0.5 group-hover:translate-x-0.5 group-hover:text-white/80"
      />
    </motion.button>
  )
}

export function Overview({ sugg, cleanupPart }: { sugg: Suggestion[]; cleanupPart: number }) {
  const apps = useApp((s) => s.apps)
  const disk = useApp((s) => s.disk)
  const cleanupLoading = useApp((s) => s.cleanupLoading)
  const fda = useApp((s) => s.status.fullDiskAccess)
  const dryRun = useApp((s) => s.settings.dryRun)
  const go = useApp((s) => s.go)
  const open = useApp((s) => s.open)
  const openAccess = useApp((s) => s.openAccess)
  const load = useApp((s) => s.load)

  const [startup, setStartup] = useState<StartupItem[] | null>(null)
  const [journal, setJournal] = useState<JournalEntry[] | null>(null)
  useEffect(() => {
    api.listStartup().then(setStartup).catch(() => setStartup([]))
    api.readJournal(500).then(setJournal).catch(() => setJournal([]))
  }, [])

  const used = disk ? disk.totalBytes - disk.freeBytes : 0
  const usedPct = disk && disk.totalBytes > 0 ? used / disk.totalBytes : 0
  const appsSize = apps.reduce((s, a) => s + (a.sizeBytes ?? 0), 0)
  const suggSize = sugg.reduce((s, x) => s + (x.app.sizeBytes ?? 0), 0)
  const startupOn = startup?.filter((s) => s.enabled).length ?? 0
  // Les entrées « app.start » ne sont pas des actions de l'utilisateur.
  const actions = journal?.filter((e) => e.action !== 'app.start') ?? []
  const lastAction = actions[0]?.at ?? null
  const pctLabel = Math.round(usedPct * 100).toLocaleString(locale())

  return (
    <section className="px-16 pb-4 pt-6">
      <h2 className="mb-5 text-2xl font-bold tracking-tight text-white">{t('Vue d’ensemble')}</h2>
      <div className="grid grid-cols-2 gap-5 xl:grid-cols-4">
        <Kpi
          i={0}
          icon={HardDrive}
          tint="from-violet-400 to-fuchsia-500"
          label={t('Espace libre')}
          value={disk ? formatBytes(disk.freeBytes) : '—'}
          meter={usedPct}
          detail={disk ? t('{pct} % du disque utilisé', { pct: pctLabel }) : t('Disque inconnu')}
        />
        <Kpi
          i={1}
          icon={LayoutGrid}
          tint="from-blue-400 to-cyan-500"
          label={t('Applications')}
          value={apps.length.toLocaleString(locale())}
          detail={t('{size} sur le disque', { size: formatBytes(appsSize) })}
        />
        <Kpi
          i={2}
          icon={Wand2}
          tint="from-amber-400 to-orange-600"
          label={t('Probablement inutiles')}
          value={sugg.length.toLocaleString(locale())}
          detail={sugg.length ? t('{size} à récupérer', { size: formatBytes(suggSize) }) : t('Tout semble utilisé')}
        />
        <Kpi
          i={3}
          icon={Rocket}
          tint="from-emerald-400 to-green-600"
          label={t('Au démarrage')}
          value={startup ? startupOn.toLocaleString(locale()) : '—'}
          meter={startup && startup.length ? startupOn / startup.length : undefined}
          detail={startup ? plural(startup.length, 'actif sur {n} élément', 'actifs sur {n} éléments') : t('Chargement…')}
        />
      </div>

      <h2 className="mb-5 mt-12 text-2xl font-bold tracking-tight text-white">{t('Raccourcis')}</h2>
      <div className="grid grid-cols-2 gap-5 xl:grid-cols-3">
        <Shortcut
          i={4}
          icon={Wand2}
          tint="from-amber-400 to-orange-600"
          title={t('Examiner les suggestions')}
          detail={plural(sugg.length, '{n} app à revoir', '{n} apps à revoir')}
          onClick={() => open({ type: 'suggestions' })}
        />
        <Shortcut
          i={5}
          icon={Sparkles}
          tint="from-emerald-400 to-green-600"
          title={t('Nettoyer le système')}
          detail={cleanupLoading ? t('Analyse en cours…') : t('{size} sans risque', { size: formatBytes(cleanupPart) })}
          onClick={() => go('cleanup')}
        />
        <Shortcut
          i={6}
          icon={HardDrive}
          tint="from-violet-400 to-fuchsia-500"
          title={t('Analyser le disque')}
          detail={t('Voir où va chaque gigaoctet')}
          onClick={() => go('disk')}
        />
        <Shortcut
          i={7}
          icon={Trash2}
          tint="from-rose-400 to-red-600"
          title={t('Désinstaller des apps')}
          detail={t('Avec leurs fichiers restants')}
          onClick={() => go('apps')}
        />
        <Shortcut
          i={8}
          icon={Rocket}
          tint="from-sky-400 to-indigo-500"
          title={t('Éléments au démarrage')}
          detail={t('Accélérer l’ouverture de session')}
          onClick={() => go('startup')}
        />
        {fda ? (
          <Shortcut
            i={9}
            icon={ScrollText}
            tint="from-teal-400 to-sky-600"
            title={t('Journal d’activité')}
            detail={lastAction ? t('Dernière action {when}', { when: formatRelative(lastAction) }) : t('Aucune action pour l’instant')}
            onClick={() => go('journal')}
          />
        ) : (
          <Shortcut
            i={9}
            icon={ShieldCheck}
            tint="from-teal-400 to-sky-600"
            title={t('Accès complet au disque')}
            detail={t('Pour analyser tout le Mac')}
            onClick={openAccess}
          />
        )}
      </div>

      <motion.div {...rise(10)} className="mt-6 flex items-center gap-3 text-sm text-white/40">
        <button
          type="button"
          data-focusable
          onClick={() => load(true)}
          className="inline-flex items-center gap-2 rounded-full px-3 py-1.5 font-semibold text-white/60 outline-none transition-colors hover:bg-white/10 hover:text-white focus-visible:bg-white/15 focus-visible:text-white"
        >
          <RefreshCw size={14} /> {t('Réanalyser le Mac')}
        </button>
        <span>·</span>
        <span>{dryRun ? t('Mode simulation : rien n’est supprimé') : t('Actions réelles activées')}</span>
      </motion.div>
    </section>
  )
}
