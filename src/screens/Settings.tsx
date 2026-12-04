import { AnimatePresence } from 'framer-motion'
import { CheckCircle2, FlaskConical, HardDrive, RefreshCw, ShieldCheck, TriangleAlert } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import type { BackendInfo } from '../bindings/BackendInfo'
import { Sheet } from '../components/Sheet'
import { Button, Toggle } from '../components/ui'
import { api } from '../lib/api'
import { DISABLE_DRY_RUN_PHRASE } from '../lib/mock-api'
import { useApp } from '../store/app'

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

export function Settings() {
  const settings = useApp((s) => s.settings)
  const setSettings = useApp((s) => s.setSettings)
  const fda = useApp((s) => s.status.fullDiskAccess)
  const load = useApp((s) => s.load)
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
      <h1 className="text-6xl font-bold tracking-tight text-white">Réglages</h1>
      <div className="mt-10 grid max-w-5xl gap-6">
        <Card icon={<FlaskConical size={22} />} title="Mode simulation">
          <div className="flex items-center gap-6">
            <p className="flex-1">
              Activé, BroomMyMac montre ce qu’il ferait sans rien modifier. Chaque simulation est inscrite au journal.
              {!settings.dryRun && <b className="text-red-300"> Désactivé : les actions sont réelles.</b>}
            </p>
            <Toggle on={settings.dryRun} onChange={onToggle} label="Mode simulation" />
          </div>
        </Card>
        <Card icon={<HardDrive size={22} />} title="Accès complet au disque">
          <div className="flex items-start gap-6">
            <div className="flex-1">
              {fda ? (
                <span className="flex items-center gap-2 text-emerald-300">
                  <CheckCircle2 size={18} /> Accordé : l’analyse est complète.
                </span>
              ) : (
                <>
                  <span className="flex items-center gap-2 text-amber-200">
                    <TriangleAlert size={18} /> Non accordé : l’analyse est partielle.
                  </span>
                  <span className="mt-2 block">
                    macOS cache alors les conteneurs des apps App Store (leur dernière utilisation reste inconnue),
                    la Corbeille, le Bureau et les Documents. « Autoriser… » vous guide : un seul interrupteur à
                    activer, BroomMyMac détecte l’accès tout seul.
                  </span>
                </>
              )}
            </div>
            {fda ? (
              <Button icon={<RefreshCw size={16} />} onClick={() => load(true)}>Réanalyser</Button>
            ) : (
              <Button variant="primary" onClick={() => useApp.getState().openAccess()}>Autoriser…</Button>
            )}
          </div>
        </Card>
        <Card icon={<ShieldCheck size={22} />} title="Confidentialité">
          100 % local : aucune télémétrie, aucun compte, aucune connexion réseau. Les applications Apple du système,
          les logiciels de sécurité et BroomMyMac lui-même sont protégés. Les fichiers vont dans la Corbeille par défaut.
        </Card>
        {info && (
          <p className="font-mono text-xs text-white/35">
            BroomMyMac {info.version} · plateforme {info.platform} · données {info.dataDir}
          </p>
        )}
      </div>

      <AnimatePresence>
        {asking && (
          <Sheet
            title="Désactiver la simulation ?"
            subtitle="Les désinstallations et nettoyages deviendront réels (Corbeille par défaut)."
            onClose={() => setAsking(false)}
            width="max-w-xl"
            footer={
              <>
                <div className="flex-1" />
                <Button variant="ghost" onClick={() => setAsking(false)}>Annuler</Button>
                <Button variant="danger" disabled={phrase.trim() !== DISABLE_DRY_RUN_PHRASE} onClick={confirmDisable}>
                  Désactiver
                </Button>
              </>
            }
          >
            <p className="text-white/70">
              Pour confirmer, tapez <b className="text-white">{DISABLE_DRY_RUN_PHRASE}</b> :
            </p>
            <input
              data-autofocus
              data-focusable
              value={phrase}
              onChange={(e) => setPhrase(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && phrase.trim() === DISABLE_DRY_RUN_PHRASE && confirmDisable()}
              aria-label="Phrase de confirmation"
              className="mt-3 h-12 w-full rounded-xl border border-white/15 bg-white/5 px-4 text-lg text-white outline-none focus:ring-2 focus:ring-white/50"
            />
            {error && <p className="mt-3 text-red-300">{error}</p>}
          </Sheet>
        )}
      </AnimatePresence>
    </div>
  )
}
