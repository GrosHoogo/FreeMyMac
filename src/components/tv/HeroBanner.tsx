// Bannière d'accueil : l'espace récupérable en très grand et l'action principale.

import { motion } from 'framer-motion'
import { ArrowRight, Sparkles } from 'lucide-react'
import type { DiskUsage } from '../../bindings/DiskUsage'
import { formatBytes } from '../../lib/format'
import { Button } from '../ui'
import { t } from '../../i18n'
import { Rich } from '../../i18n/Rich'

type Props = {
  reclaimable: number
  appsPart: number
  cleanupPart: number
  cleanupLoading?: boolean
  disk: DiskUsage | null
  onReview: () => void
  onClean: () => void
}

export function HeroBanner({ reclaimable, appsPart, cleanupPart, cleanupLoading, disk, onReview, onClean }: Props) {
  const used = disk ? disk.totalBytes - disk.freeBytes : 0
  const pct = disk ? used / disk.totalBytes : 0
  const afterPct = disk ? Math.max(0, used - reclaimable) / disk.totalBytes : 0
  return (
    <section className="relative px-16 pb-6 pt-36">
      <motion.p
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        className="flex items-center gap-2 text-lg font-medium text-white/60"
      >
        <Sparkles size={18} /> {t('Espace récupérable estimé')}
      </motion.p>
      <motion.h1
        initial={{ opacity: 0, y: 20 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ delay: 0.05, type: 'spring', stiffness: 120, damping: 18 }}
        className="mt-1 text-[112px] font-bold leading-none tracking-[-0.04em] text-white"
      >
        {formatBytes(reclaimable)}
      </motion.h1>
      <motion.p
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        transition={{ delay: 0.15 }}
        className="mt-4 max-w-2xl text-xl leading-relaxed text-white/65"
      >
        {t('{size} dans des applications probablement inutiles,', { size: formatBytes(appsPart) })}{' '}
        {cleanupLoading
          ? t('caches et journaux en cours d’analyse…')
          : t('{size} de caches, journaux et vieux installeurs.', { size: formatBytes(cleanupPart) })}{' '}
        {t("Rien n'est supprimé sans votre accord.")}
      </motion.p>
      <motion.div
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ delay: 0.2 }}
        className="mt-8 flex gap-4"
      >
        <Button variant="primary" size="lg" icon={<ArrowRight size={20} />} onClick={onReview}>
          {t('Examiner les suggestions')}
        </Button>
        <Button size="lg" onClick={onClean}>
          {t('Nettoyer le système')}
        </Button>
      </motion.div>

      {disk && (
        <div className="mt-12 max-w-3xl">
          <div className="mb-2 flex justify-between text-sm text-white/55">
            <span>
              <Rich bold="text-white/85" text={t('Disque : <b>{used}</b> utilisés sur {total}', { used: formatBytes(used), total: formatBytes(disk.totalBytes) })} />
            </span>
            <span>
              <Rich bold="text-white/85" text={t('<b>{free}</b> libres', { free: formatBytes(disk.freeBytes) })} />
            </span>
          </div>
          <div className="relative h-2.5 overflow-hidden rounded-full bg-white/10">
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: pct }}
              transition={{ duration: 1.1, ease: [0.22, 1, 0.36, 1] }}
              className="absolute inset-0 origin-left rounded-full bg-gradient-to-r from-amber-300 to-rose-400"
            />
            <motion.div
              initial={{ scaleX: 0 }}
              animate={{ scaleX: afterPct }}
              transition={{ duration: 1.1, delay: 0.3, ease: [0.22, 1, 0.36, 1] }}
              className="absolute inset-0 origin-left rounded-full bg-white/85"
            />
          </div>
          <p className="mt-2 text-xs text-white/40">{t("En blanc : l'occupation après avoir appliqué toutes les suggestions.")}</p>
        </div>
      )}
    </section>
  )
}
