import type { ReactNode } from 'react'
import { t } from '../../i18n'

type Props = {
  title: string
  subtitle?: string
  children: ReactNode
  empty?: string
}

/** Rangée horizontale de cartes. Le padding vertical laisse de la place au zoom. */
export function CardRow({ title, subtitle, children, empty }: Props) {
  const isEmpty = Array.isArray(children) && children.length === 0
  return (
    <section className="mt-4">
      <div className="flex items-baseline gap-4 px-16">
        <h2 className="text-[26px] font-semibold tracking-tight text-white">{title}</h2>
        {subtitle && <p className="text-[15px] text-white/50">{subtitle}</p>}
      </div>
      {isEmpty ? (
        <p className="px-16 py-8 text-white/40">{empty ?? t('Rien à afficher.')}</p>
      ) : (
        <div role="list" className="no-scrollbar flex scroll-px-16 gap-8 overflow-x-auto px-16 pb-14 pt-7">
          {children}
        </div>
      )}
    </section>
  )
}
