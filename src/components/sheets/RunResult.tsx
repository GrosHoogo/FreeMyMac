// Écran de résultat commun (désinstallation, nettoyage) et animation d'attente.

import { motion } from 'framer-motion'
import { CheckCircle2, FlaskConical } from 'lucide-react'
import { formatBytes } from '../../lib/format'
import type { SimReport } from '../../types/ui'
import { Pill } from '../ui'

export function Running({ label }: { label: string }) {
  return (
    <div className="flex flex-col items-center py-16">
      <motion.div
        className="size-16 rounded-full border-4 border-white/15 border-t-white"
        animate={{ rotate: 360 }}
        transition={{ repeat: Infinity, duration: 0.9, ease: 'linear' }}
      />
      <p className="mt-6 text-lg text-white/70">{label}</p>
    </div>
  )
}

const STATUS = {
  simulated: { label: 'Simulé', tone: 'good' },
  done: { label: 'Fait', tone: 'good' },
  refused: { label: 'Refusé', tone: 'warn' },
  failed: { label: 'Échec', tone: 'bad' },
} as const

export function RunResult({ report, verb }: { report: SimReport; verb: string }) {
  const simulated = report.dryRun
  return (
    <div>
      <div className="flex items-center gap-4 rounded-3xl bg-white/[0.06] p-6">
        {simulated ? <FlaskConical size={36} className="text-emerald-300" /> : <CheckCircle2 size={36} className="text-emerald-300" />}
        <div>
          <p className="text-2xl font-semibold text-white">
            {simulated ? `${formatBytes(report.bytes)} seraient ${verb}` : `${formatBytes(report.bytes)} ${verb}`}
          </p>
          <p className="text-white/55">
            {simulated
              ? 'Simulation : aucun fichier n’a été modifié. Chaque action est inscrite au journal.'
              : 'Les fichiers sont dans la Corbeille (récupérables), les réglages .plist sauvegardés. Chaque action est inscrite au journal.'}
          </p>
        </div>
      </div>
      <ul className="mt-5 divide-y divide-white/5">
        {report.outcomes.map((o, i) => (
          <li key={i} className="flex items-center gap-4 py-2.5">
            <Pill tone={STATUS[o.status].tone}>{STATUS[o.status].label}</Pill>
            <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-white/75">{o.target}</span>
            {o.message && <span className="text-sm text-white/40">{o.message}</span>}
          </li>
        ))}
      </ul>
    </div>
  )
}
