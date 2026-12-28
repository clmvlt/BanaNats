import { expect, test } from 'vitest'
import { purgeCount, purgeOptions } from './purge'

test('une saisie incomplète ne devient jamais une purge totale', () => {
	for (const amount of ['', '0', '-1', '1.5', 'abc', '99999999999999999999']) expect(purgeOptions('last', amount)).toBeNull()
	expect(purgeOptions('last', '7')).toEqual({ last: 7 })
	expect(purgeOptions('all', '7')).toEqual({})
})
test("l'aperçu compte les messages supprimés", () => {
	expect(purgeCount(10, {})).toBe(10)
	expect(purgeCount(10, { last: 4 })).toBe(4)
	expect(purgeCount(10, { last: 50 })).toBe(10)
})
