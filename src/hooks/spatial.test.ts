import { describe, expect, it } from 'vitest'
import { pickNext } from './useSpatialNav'

const rect = (x: number, y: number, w = 100, h = 60) =>
  ({ left: x, top: y, right: x + w, bottom: y + h, width: w, height: h, x, y }) as DOMRect

// Deux rangées de trois cartes.
const grid = [
  [0, 0], [150, 0], [300, 0],
  [0, 200], [150, 200], [300, 200],
].map(([x, y], i) => ({ el: { id: i } as unknown as Element, rect: rect(x, y) }))
const id = (el: Element | null) => (el as unknown as { id: number } | null)?.id

describe('pickNext', () => {
  const others = (i: number) => grid.filter((_, j) => j !== i)
  it('va à droite dans la même rangée', () => {
    expect(id(pickNext(grid[0].rect, others(0), 'right'))).toBe(1)
  })
  it('descend vers la carte alignée', () => {
    expect(id(pickNext(grid[1].rect, others(1), 'down'))).toBe(4)
  })
  it('ne sort pas de la grille', () => {
    expect(pickNext(grid[2].rect, others(2), 'right')).toBeNull()
    expect(pickNext(grid[0].rect, others(0), 'up')).toBeNull()
  })
  it('préfère rester dans la rangée plutôt que sauter en diagonale', () => {
    const far = { el: { id: 9 } as unknown as Element, rect: rect(160, 210) }
    expect(id(pickNext(grid[0].rect, [far, grid[2]], 'right'))).toBe(2)
  })
})
