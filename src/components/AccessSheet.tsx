// Fenêtre « Accès complet au disque » : explique, ouvre le bon réglage, puis
// surveille l'autorisation et lance l'analyse toute seule dès qu'elle est accordée.
// macOS interdit à une app de s'accorder cet accès : le dernier clic reste à l'utilisateur.

import { motion } from 'framer-motion'
import { AppWindow, CheckCircle2, FolderOpen, HardDrive, Lock, Settings2, ShieldCheck, TriangleAlert } from 'lucide-react'
import { useEffect, useState } from 'react'
import { setAutoScan, setPromptMode } from '../lib/access'
import { api } from '../lib/api'
import { useApp } from '../store/app'
import { Sheet } from './Sheet'
import { Button } from './ui'
import { t } from '../i18n'
import { Rich } from '../i18n/Rich'

type Phase = 'intro' | 'waiting' | 'granted'

/** Ligne factice imitant celle des Réglages Système, interrupteur animé. */
function SettingsRowPreview({ highlight }: { highlight: boolean }) {
  return (
    <div className={`flex items-center gap-4 rounded-2xl border px-5 py-3.5 transition-colors ${highlight ? 'border-sky-400/50 bg-sky-400/10' : 'border-white/10 bg-white/[0.04]'}`}>
      <div className="grid size-9 place-items-center rounded-[10px] bg-gradient-to-br from-sky-400 to-indigo-600">
        <HardDrive size={18} className="text-white" />
      </div>
      <span className="flex-1 text-[16px] text-white">FreeMyMac</span>
      <div className="relative h-7 w-12 rounded-full bg-white/20">
        <motion.div
          className="absolute inset-0 rounded-full bg-[#0a84ff]"
          animate={{ opacity: [0, 0, 1, 1, 0] }}
          transition={{ repeat: Infinity, duration: 2.6, times: [0, 0.35, 0.45, 0.85, 1] }}
        />
        <motion.span
          className="absolute top-0.5 size-6 rounded-full bg-white shadow"
          animate={{ left: [2, 2, 22, 22, 2] }}
          transition={{ repeat: Infinity, duration: 2.6, times: [0, 0.35, 0.45, 0.85, 1] }}
        />
      </div>
    </div>
  )
}

function Step({ n, active, done, children }: { n: number; active: boolean; done: boolean; children: React.ReactNode }) {
  return (
    <li className={`flex items-start gap-4 transition-opacity ${active || done ? 'opacity-100' : 'opacity-45'}`}>
      <span
        className={`grid size-8 shrink-0 place-items-center rounded-full text-sm font-bold ${
          done ? 'bg-emerald-400 text-black' : active ? 'bg-white text-black' : 'bg-white/10 text-white/70'
        }`}
      >
        {done ? '✓' : n}
      </span>
      <div className="pt-1 text-[16px] leading-relaxed text-white/80">{children}</div>
    </li>
  )
}

export function AccessSheet({ onClose }: { onClose: () => void }) {
  const [phase, setPhase] = useState<Phase>('intro')
  // Lancé par `npm run tauri dev`, le programme n'est pas FreeMyMac.app : l'interrupteur
  // « FreeMyMac » des Réglages ne le concerne pas, macOS suit le terminal qui l'a lancé.
  const [bundled, setBundled] = useState(true)
  const [bundleNote, setBundleNote] = useState('')
  useEffect(() => {
    api.backendInfo().then((i) => setBundled(i.bundled)).catch(() => {})
  }, [])

  // Surveillance : dès que macOS accorde l'accès, on enchaîne.
  useEffect(() => {
    if (phase !== 'waiting') return
    const timer = setInterval(async () => {
      const status = await api.systemStatus()
      if (!status.fullDiskAccess) return
      clearInterval(timer)
      useApp.setState({ status })
      setPhase('granted')
    }, 1500)
    return () => clearInterval(timer)
  }, [phase])

  useEffect(() => {
    if (phase !== 'granted') return
    const done = setTimeout(() => {
      setAutoScan(false)
      onClose()
      useApp.getState().afterAccessGranted()
    }, 1400)
    return () => clearTimeout(done)
  }, [phase, onClose])

  const openSettings = () => {
    // Si l'app est quittée puis rouverte à la main, l'analyse repartira au lancement.
    setAutoScan(true)
    api.openFullDiskAccessSettings()
    setPhase('waiting')
  }

  return (
    <Sheet
      title={phase === 'granted' ? t('Accès accordé') : t('Laissez FreeMyMac voir tout le Mac')}
      subtitle={phase === 'granted' ? t('L’analyse complète démarre.') : t('Une seule autorisation, à donner une fois.')}
      onClose={onClose}
      width="max-w-2xl"
      footer={
        phase === 'intro' ? (
          <>
            <button
              type="button"
              className="text-sm text-white/40 underline-offset-4 hover:text-white/70 hover:underline"
              onClick={() => {
                setPromptMode('never')
                onClose()
              }}
            >
              {t('Ne plus demander')}
            </button>
            <div className="flex-1" />
            <Button variant="ghost" onClick={onClose}>{t('Plus tard')}</Button>
            <Button variant="primary" icon={<Settings2 size={18} />} onClick={openSettings} data-autofocus>
              {t('Ouvrir les Réglages')}
            </Button>
          </>
        ) : phase === 'waiting' ? (
          <>
            <Button variant="ghost" icon={<FolderOpen size={16} />} onClick={() => api.revealSelf()}>
              {t('Absent de la liste ?')}
            </Button>
            <div className="flex-1" />
            <Button variant="ghost" onClick={onClose}>{t('Fermer')}</Button>
            <Button onClick={() => api.openFullDiskAccessSettings()}>{t('Rouvrir les Réglages')}</Button>
          </>
        ) : null
      }
    >
      {phase === 'granted' ? (
        <div className="flex flex-col items-center py-10">
          <motion.div initial={{ scale: 0.4, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ type: 'spring', stiffness: 260, damping: 16 }}>
            <CheckCircle2 size={88} className="text-emerald-300" />
          </motion.div>
          <p className="mt-6 text-lg text-white/70">{t('Documents, Téléchargements, Bureau et données des apps sont maintenant visibles.')}</p>
        </div>
      ) : (
        <div className="space-y-6">
          {phase === 'intro' && (
            <p className="text-[16px] leading-relaxed text-white/65">
              {t('Sans cet accès, macOS cache à FreeMyMac vos Documents, le Bureau, les Téléchargements et les données des apps : près de la moitié du disque reste invisible. FreeMyMac ne fait que lire ; rien n’est supprimé sans votre accord.')}
            </p>
          )}
          <ol className="space-y-4">
            <Step n={1} active={phase === 'intro'} done={phase === 'waiting'}>
              <Rich text={t('Cliquez sur <b>Ouvrir les Réglages</b> : la bonne page s’ouvre directement.')} />
            </Step>
            <Step n={2} active={phase === 'waiting'} done={false}>
              <Rich text={t('Activez <b>FreeMyMac</b> dans la liste (mot de passe ou Touch ID demandé par macOS).')} />
            </Step>
            <Step n={3} active={phase === 'waiting'} done={false}>
              <Rich text={t('Si macOS propose <b>Quitter et rouvrir</b>, choisissez <b>Plus tard</b> : FreeMyMac détecte l’accès sans redémarrer.')} />
            </Step>
          </ol>
          <SettingsRowPreview highlight={phase === 'waiting'} />
          {!bundled && (
            <div role="alert" className="flex items-start gap-3 rounded-2xl border border-amber-300/25 bg-amber-300/10 px-4 py-3 text-sm leading-relaxed text-amber-100">
              <TriangleAlert size={16} className="mt-0.5 shrink-0" />
              <div className="min-w-0 flex-1">
                <p>
                  <Rich
                    bold="text-white"
                    text={t('Mode développement : FreeMyMac tourne hors de son app (<b>npm run tauri dev</b>). macOS ne l’affiche pas dans la liste et applique l’autorisation du terminal qui l’a lancé. Pour l’accès complet au disque, ouvrez la vraie app <b>FreeMyMac.app</b>.')}
                  />
                </p>
                <div className="mt-3 flex items-center gap-3">
                  <Button
                    icon={<AppWindow size={16} />}
                    onClick={() =>
                      api
                        .openAppBundle()
                        .then(() => setBundleNote(t('FreeMyMac.app s’ouvre : donnez-lui l’accès depuis sa propre fenêtre.')))
                        .catch(() => setBundleNote(t('FreeMyMac.app n’est pas encore compilée : lancez « npm run app » dans le terminal.')))
                    }
                  >
                    {t('Ouvrir FreeMyMac.app')}
                  </Button>
                  {bundleNote && <span className="text-amber-100/80">{bundleNote}</span>}
                </div>
              </div>
            </div>
          )}
          {phase === 'waiting' ? (
            <div className="flex items-center gap-3 text-white/60">
              <motion.span
                className="size-4 rounded-full border-2 border-white/20 border-t-white"
                animate={{ rotate: 360 }}
                transition={{ repeat: Infinity, duration: 0.9, ease: 'linear' }}
              />
              {t('En attente de votre autorisation… FreeMyMac la détectera tout seul.')}
            </div>
          ) : (
            <p className="flex items-start gap-2 text-sm text-white/40">
              <Lock size={15} className="mt-0.5 shrink-0" />
              {t('macOS n’autorise aucune app à s’accorder cet accès elle-même : ce clic vous revient, et vous pouvez le retirer à tout moment.')}
            </p>
          )}
          <p className="flex items-center gap-2 text-sm text-white/40">
            <ShieldCheck size={15} /> {t('100 % local · aucune donnée ne quitte le Mac')}
          </p>
        </div>
      )}
    </Sheet>
  )
}
