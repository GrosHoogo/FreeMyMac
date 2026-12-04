import { describe, expect, it } from 'vitest'
import { selectionTotal } from './disk'

describe('selectionTotal', () => {
  it('ne compte pas deux fois un élément dont le dossier parent est choisi', () => {
    const sel = new Map([
      ['/Users/me/Downloads', 10],
      ['/Users/me/Downloads/big.iso', 6],
      ['/Users/me/Downloads2', 3],
      ['/Users/me/Movies/a.mov', 4],
    ])
    expect(selectionTotal(sel)).toBe(17)
  })
})
