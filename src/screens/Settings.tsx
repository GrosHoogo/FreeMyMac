import { AnimatePresence } from 'framer-motion'
import { CheckCircle2, FlaskConical, HardDrive, Languages, RefreshCw, ShieldCheck, ShieldOff, TriangleAlert } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { BackendInfo } from '../bindings/BackendInfo'
import { Sheet } from '../components/Sheet'
import { Button, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { DISABLE_DRY_RUN_PHRASE } from '../lib/mock-api'
import { useApp } from '../store/app'
import { lang, saveLang, t, type Lang } from '../i18n'
import { Rich } from '../i18n/Rich'

function Card({ icon, title, children }: { icon: ReactNode; title: string; children: ReactNode }) {
  return (
    <section className="rounded-3xl border border-white/10 bg-white/[0.05] p-7 backdrop-blur-xl">
      <div className="mb-3 flex items-center gap-3 text-xl font-semibold text-white">
        {icon} {title}
      </div>
      <div className="text-[15px] leading-relaxed text-white/60">{children}</div>
    </section>
  )
}

const LANGUAGES: { id: Lang; label: string }[] = [
  { id: 'en', label: 'English' },
  { id: 'fr', label: 'Français' },
]

/** Choix de la langue : enregistrée, transmise au backend, puis l'interface se recharge. */
function LanguagePicker() {
  const current = lang()
  const choose = async (l: Lang) => {
    if (l === current) return
    saveLang(l)
    await api.setLanguage(l).catch(() => {})
    location.reload()
  }
  return (
    <div role="radiogroup" aria-label={t('Langue')} className="flex gap-1 rounded-full border border-white/10 bg-white/[0.06] p-1">
      {LANGUAGES.map((l) => (
        <button
          key={l.id}
          type="button"
          role="radio"
          aria-checked={l.id === current}
          data-focusable
          onClick={() => choose(l.id)}
          className={`rounded-full px-5 py-2 text-[15px] font-semibold outline-none transition-colors focus-visible:ring-2 focus-visible:ring-white/60 ${
            l.id === current ? 'bg-white text-black' : 'text-white/70 hover:bg-white/10 hover:text-white'
          }`}
        >
          {l.label}
        </button>
      ))}
    </div>
  )
}

/** Boutons de la carte « Accès complet au disque » : autoriser, ou retirer l'accès. */
function AccessActions() {
  const fda = useApp((s) => s.status.fullDiskAccess)
  const load = useApp((s) => s.load)
  const [step, setStep] = useState<'idle' | 'confirm' | 'busy'>('idle')
  const [note, setNote] = useState<{ tone: 'ok' | 'warn'; text: string } | null>(null)

  const revoke = async () => {
    setStep('busy')
    try {
      const status = await api.revokeFullDiskAccess()
      useApp.setState({ status })
      setNote(
        status.fullDiskAccess
          ? { tone: 'warn', text: t('Accès retiré. Quittez et rouvrez FreeMyMac pour que macOS l’applique.') }
          : { tone: 'ok', text: t('Accès retiré. Vous pouvez le redonner ici à tout moment.') },
      )
    } catch (e) {
      setNote({ tone: 'warn', text: String(e) })
      api.openFullDiskAccessSettings().catch(() => {})
    }
    setStep('idle')
  }

  return (
    <div className="flex flex-col items-end gap-3">
      {step === 'confirm' ? (
        <div className="flex max-w-sm flex-col items-end gap-3 text-right">
          <p className="text-sm text-white/60">
            {t('FreeMyMac ne verra plus vos Documents, le Bureau, les Téléchargements ni les données des apps. Rien n’est supprimé.')}
          </p>
          <div className="flex gap-2">
            <Button variant="ghost" onClick={() => setStep('idle')}>{t('Annuler')}</Button>
            <Button variant="danger" icon={<ShieldOff size={16} />} onClick={revoke} data-autofocus>
              {t('Retirer l’accès')}
            </Button>
          </div>
        </div>
      ) : fda ? (
        <div className="flex gap-2">
          <Button icon={<RefreshCw size={16} />} onClick={() => load(true)}>{t('Réanalyser')}</Button>
          <Button variant="ghost" icon={<ShieldOff size={16} />} disabled={step === 'busy'} onClick={() => { setNote(null); setStep('confirm') }}>
            {t('Retirer l’accès…')}
          </Button>
        </div>
      ) : (
        <Button variant="primary" onClick={() => { setNote(null); useApp.getState().openAccess() }}>{t('Autoriser…')}</Button>
      )}
      {note && (
        <p role="status" className={`max-w-sm text-right text-sm ${note.tone === 'ok' ? 'text-emerald-300' : 'text-amber-200'}`}>
          {note.text}
        </p>
      )}
    </div>
  )
}

export function Settings() {
  const settings = useApp((s) => s.settings)
  const setSettings = useApp((s) => s.setSettings)
  const fda = useApp((s) => s.status.fullDiskAccess)
  const [info, setInfo] = useState<BackendInfo | null>(null)
  const [asking, setAsking] = useState(false)
  const [phrase, setPhrase] = useState('')
  const [error, setError] = useState('')

  useEffect(() => {
    api.backendInfo().then(setInfo)
  }, [])

  const onToggle = async (enable: boolean) => {
    if (enable) setSettings(await api.setDryRun(true))
    else {
      setPhrase('')
      setError('')
      setAsking(true)
    }
  }

  const confirmDisable = async () => {
    try {
      setSettings(await api.setDryRun(false, phrase))
      setAsking(false)
    } catch (e) {
      setError(String(e))
    }
  }

  return (
    <div className="px-16 pb-32 pt-32">
      <h1 className="text-6xl font-bold tracking-tight text-white">{t('Réglages')}</h1>
      <div className="mt-10 grid max-w-5xl gap-6">
        <Card icon={<FlaskConical size={22} />} title={t('Mode simulation')}>
          <div className="flex items-center gap-6">
            <p className="flex-1">
              {t('Activé, FreeMyMac montre ce qu’il ferait sans rien modifier. Chaque simulation est inscrite au journal.')}
              {!settings.dryRun && <b className="text-red-300"> {t('Désactivé : les actions sont réelles.')}</b>}
            </p>
            <Toggle on={settings.dryRun} onChange={onToggle} label={t('Mode simulation')} />
          </div>
        </Card>
        <Card icon={<HardDrive size={22} />} title={t('Accès complet au disque')}>
          <div className="flex items-start gap-6">
            <div className="flex-1">
              {fda ? (
                <span className="flex items-center gap-2 text-emerald-300">
                  <CheckCircle2 size={18} /> {t('Accordé : l’analyse est complète.')}
                </span>
              ) : (
                <>
                  <span className="flex items-center gap-2 text-amber-200">
                    <TriangleAlert size={18} /> {t('Non accordé : l’analyse est partielle.')}
                  </span>
                  <span className="mt-2 block">
                    {t('macOS cache alors les conteneurs des apps App Store (leur dernière utilisation reste inconnue), la Corbeille, le Bureau et les Documents. « Autoriser… » vous guide : un seul interrupteur à activer, FreeMyMac détecte l’accès tout seul.')}
                  </span>
                </>
              )}
            </div>
            <AccessActions />
          </div>
        </Card>
        <Card icon={<Languages size={22} />} title={t('Langue')}>
          <div className="flex items-center gap-6">
            <p className="flex-1">{t('Langue de l’interface et des messages. FreeMyMac se recharge pour l’appliquer.')}</p>
            <LanguagePicker />
          </div>
        </Card>
        <Card icon={<ShieldCheck size={22} />} title={t('Confidentialité')}>
          {t('100 % local : aucune télémétrie, aucun compte, aucune connexion réseau. Les applications Apple du système, les logiciels de sécurité et FreeMyMac lui-même sont protégés. Les fichiers vont dans la Corbeille par défaut.')}
        </Card>
        {info && (
          <p className="font-mono text-xs text-white/35">
            {t('FreeMyMac {version} · plateforme {platform} · données {dir}', { version: info.version, platform: info.platform, dir: info.dataDir })}
          </p>
        )}
      </div>

      <AnimatePresence>
        {asking && (
          <Sheet
            title={t('Désactiver la simulation ?')}
            subtitle={t('Les désinstallations et nettoyages deviendront réels (Corbeille par défaut).')}
            onClose={() => setAsking(false)}
            width="max-w-xl"
            footer={
              <>
                <div className="flex-1" />
                <Button variant="ghost" onClick={() => setAsking(false)}>{t('Annuler')}</Button>
                <Button variant="danger" disabled={phrase.trim() !== DISABLE_DRY_RUN_PHRASE} onClick={confirmDisable}>
                  {t('Désactiver')}
                </Button>
              </>
            }
          >
            <p className="text-white/70">
              <Rich text={t('Pour confirmer, tapez <b>{phrase}</b> :', { phrase: DISABLE_DRY_RUN_PHRASE })} />
            </p>
            <input
              data-autofocus
              data-focusable
              value={phrase}
              onChange={(e) => setPhrase(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && phrase.trim() === DISABLE_DRY_RUN_PHRASE && confirmDisable()}
              aria-label={t('Phrase de confirmation')}
              className="mt-3 h-12 w-full rounded-xl border border-white/15 bg-white/5 px-4 text-lg text-white outline-none focus:ring-2 focus:ring-white/50"
            />
            {error && <p className="mt-3 text-red-300">{error}</p>}
          </Sheet>
        )}
      </AnimatePresence>
    </div>
  )
}
