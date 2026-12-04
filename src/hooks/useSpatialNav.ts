// Navigation clavier spatiale, façon télécommande :
// flèches = élément le plus proche dans la direction, Entrée = activer,
// Échap = fermer le panneau ou revenir à l'accueil, ⌘1…⌘6 = onglets.
// Les éléments navigables portent l'attribut `data-focusable`.
// Un panneau ouvert (`data-nav-root`) capture la navigation.

import { useEffect } from 'react'

type Dir = 'left' | 'right' | 'up' | 'down'
const KEYS: Record<string, Dir> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' }

function center(r: DOMRect) {
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 }
}

export function pickNext(from: DOMRect, candidates: { el: Element; rect: DOMRect }[], dir: Dir): Element | null {
  const c = center(from)
  let best: Element | null = null
  let bestScore = Infinity
  for (const { el, rect } of candidates) {
    const p = center(rect)
    const dx = p.x - c.x
    const dy = p.y - c.y
    let main: number
    let cross: number
    switch (dir) {
      case 'right':
        if (rect.left < from.right - 8 || dx <= 0) continue
        main = dx
        cross = Math.abs(dy)
        break
      case 'left':
        if (rect.right > from.left + 8 || dx >= 0) continue
        main = -dx
        cross = Math.abs(dy)
        break
      case 'down':
        if (rect.top < from.bottom - 8 || dy <= 0) continue
        main = dy
        cross = Math.abs(dx)
        break
      case 'up':
        if (rect.bottom > from.top + 8 || dy >= 0) continue
        main = -dy
        cross = Math.abs(dx)
        break
    }
    // On favorise fortement l'alignement : rester dans la même rangée/colonne.
    const score = main + cross * (dir === 'left' || dir === 'right' ? 4 : 1.2)
    if (score < bestScore) {
      bestScore = score
      best = el
    }
  }
  return best
}

function isEditable(el: Element | null) {
  return el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || (el as HTMLElement | null)?.isContentEditable
}

export function useSpatialNav(opts: { onEscape: () => void; onTab: (index: number) => void }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey && /^[1-7]$/.test(e.key)) {
        e.preventDefault()
        opts.onTab(Number(e.key) - 1)
        return
      }
      if (e.key === 'Escape') {
        if (isEditable(document.activeElement)) {
          ;(document.activeElement as HTMLElement).blur()
          return
        }
        opts.onEscape()
        return
      }
      // Un élément (ex. l'arborescence du disque) a déjà traité la touche.
      if (e.defaultPrevented) return
      const dir = KEYS[e.key]
      if (!dir || e.metaKey || e.altKey || e.ctrlKey) return
      const active = document.activeElement
      // Dans un champ texte, gauche/droite déplacent le curseur.
      if (isEditable(active) && (dir === 'left' || dir === 'right')) return

      const roots = document.querySelectorAll('[data-nav-root]')
      const root: ParentNode = roots.length ? roots[roots.length - 1] : document
      const candidates = [...root.querySelectorAll('[data-focusable]')]
        .filter((el) => el !== active && !(el as HTMLButtonElement).disabled)
        .map((el) => ({ el, rect: el.getBoundingClientRect() }))
        .filter(({ rect }) => rect.width > 0 && rect.height > 0)

      e.preventDefault()
      if (!active || active === document.body || !root.contains(active)) {
        ;(candidates[0]?.el as HTMLElement | undefined)?.focus()
        return
      }
      const next = pickNext(active.getBoundingClientRect(), candidates, dir) as HTMLElement | null
      if (next) {
        next.focus({ preventScroll: true })
        next.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' })
        // En remontant tout en haut, on dévoile la bannière.
        if (dir === 'up' && next.closest('nav')) window.scrollTo({ top: 0, behavior: 'smooth' })
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [opts])
}
