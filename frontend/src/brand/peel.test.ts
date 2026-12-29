import { describe, expect, it } from 'vitest'
import { FIRST_PEEL, LAST_PEEL, peelAfter, strip } from './peel'

describe('peelAfter', () => {
	it("laisse la banane fermée jusqu'aux premiers clics insistants", () => {
		expect(peelAfter(0)).toBe(0)
		expect(peelAfter(FIRST_PEEL - 1)).toBe(0)
		expect(peelAfter(FIRST_PEEL)).toBeGreaterThan(0)
	})
	it("l'épluche entièrement au dernier", () => {
		expect(peelAfter(LAST_PEEL - 1)).toBeLessThan(1)
		expect(peelAfter(LAST_PEEL)).toBe(1)
	})
})

it('dessine chaque peau, avec la queue sur la dernière seulement', () => {
	for (const peel of [0, .5, 1]) {
		const strips = [0, 1].map(i => strip(i, 2, peel))
		expect(JSON.stringify(strips)).not.toMatch(/NaN|Infinity/)
		expect(strips.map(s => !!s.stem)).toEqual([false, true])
	}
})
