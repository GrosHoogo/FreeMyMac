import { ArrowRight } from 'lucide-react'
import { useMemo, useState } from 'react'
import { formatBytes } from '../../lib/format'
import { suggestions } from '../../lib/insights'
import { useApp } from '../../store/app'
import { Sheet } from '../Sheet'
import { AppIcon } from '../tv/AppIcon'
import { Button, Checkbox } from '../ui'
import { plural, t } from '../../i18n'

/** Revue des suggestions : rien n'est coché d'office, c'est à vous de choisir. */
export function SuggestionsSheet() {
  const apps = useApp((s) => s.apps)
  const open = useApp((s) => s.open)
  const close = useApp((s) => s.close)
  const list = useMemo(() => suggestions(apps), [apps])
  const [picked, setPicked] = useState<Set<string>>(new Set())
  const total = list.filter((s) => picked.has(s.app.id)).reduce((a, s) => a + (s.app.sizeBytes ?? 0), 0)

  const set = (id: string, v: boolean) =>
    setPicked((p) => {
      const n = new Set(p)
      if (v) n.add(id)
      else n.delete(id)
      return n
    })

  return (
    <Sheet
      title={t('Applications probablement inutiles')}
      subtitle={t('Cochez celles que vous voulez désinstaller. Vous verrez le détail avant toute action.')}
      onClose={close}
      footer={
        <>
          <Button variant="ghost" onClick={() => setPicked(new Set(list.map((s) => s.app.id)))}>{t('Tout cocher')}</Button>
          <div className="flex-1 text-right text-white/60">
            {plural(picked.size, '{n} app', '{n} apps')} · <b className="text-white">{formatBytes(total)}</b>
          </div>
          <Button
            variant="primary"
            icon={<ArrowRight size={18} />}
            disabled={picked.size === 0}
            onClick={() => open({ type: 'uninstall', appIds: [...picked] })}
          >
            {t('Continuer')}
          </Button>
        </>
      }
    >
      <ul className="flex flex-col gap-2">
        {list.map((s) => (
          <li key={s.app.id} className="flex items-center gap-4 rounded-2xl bg-white/[0.04] p-3 pr-5">
            <Checkbox checked={picked.has(s.app.id)} onChange={(v) => set(s.app.id, v)} label={s.app.name} />
            <AppIcon app={s.app} size={48} />
            <div className="min-w-0 flex-1">
              <div className="text-[17px] font-semibold text-white">{s.app.name}</div>
              <div className="text-sm text-white/50">{s.reasons.join(' · ')}</div>
            </div>
            <div className="font-semibold text-white/80">{formatBytes(s.app.sizeBytes)}</div>
          </li>
        ))}
        {list.length === 0 && <p className="py-10 text-center text-white/50">{t('Aucune suggestion pour le moment.')}</p>}
      </ul>
    </Sheet>
  )
}
