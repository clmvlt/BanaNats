import { expect, test } from 'vitest'
import { activeRules, autoRows, subjectMatches, uuid4, type AutoHeader } from './autoHeaders'

const id: AutoHeader = { name: 'X-Id', kind: 'uuid', subject: '' }

test('subjects : jokers de NATS', () => {
	for (const [pattern, subject] of [['a.b', 'a.b'], ['a.*', 'a.b'], ['a.>', 'a.b.c'], ['*.b', 'a.b'], ['>', 'a']]) expect(subjectMatches(pattern, subject)).toBe(true)
	for (const [pattern, subject] of [['a.b', 'a'], ['a', 'a.b'], ['a.*', 'a.b.c'], ['a.>', 'a'], ['a.b', 'a.c']]) expect(subjectMatches(pattern, subject)).toBe(false)
})
test('règles : subject, saisie manuelle prioritaire, noms invalides ou en double ignorés', () => {
	const orders = { ...id, subject: 'orders.>' }
	expect(activeRules([orders], 'orders.new')).toEqual([orders])
	expect(activeRules([orders], 'audit.login')).toEqual([])
	expect(activeRules([id], 'a', [{ name: 'x-id', value: '1' }])).toEqual([])
	expect(activeRules([{ ...id, name: '' }, { ...id, name: 'a b' }], 'a')).toEqual([])
	expect(activeRules([id, { ...id, kind: 'date' }], 'a')).toEqual([id])
	expect(activeRules([orders, id], 'audit.login')).toEqual([id])
})
test('valeurs : UUID v4 et nouvelles à chaque envoi', () => {
	expect(uuid4()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
	expect(autoRows([id])[0].value).not.toBe(autoRows([id])[0].value)
	expect(autoRows([{ ...id, kind: 'date' }])[0].value).toMatch(/^\d{4}-.*Z$/)
})
