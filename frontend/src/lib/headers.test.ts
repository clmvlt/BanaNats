import { expect, test } from 'vitest'
import { copiedHeaders, fromRows, headerError, ownHeaders, pastedRows, toRows } from './headers'

test('en-têtes : aller-retour, valeurs multiples et lignes vides ignorées', () => {
	const headers = { A: ['1', '2'], Lien: ['http://x:80'] }
	expect(toRows(headers)).toHaveLength(3)
	expect(fromRows(toRows(headers))).toEqual(headers)
	expect(fromRows([{ name: ' ', value: '' }])).toEqual({})
	expect(fromRows([{ name: 'Vide', value: '' }])).toEqual({ Vide: [''] })
	expect(toRows(null)).toEqual([])
})
test('en-têtes : un nom absent ou invalide est refusé', () => {
	for (const name of ['', 'nom espace', 'a:b']) {
		expect(headerError({ name, value: 'x' })).toBeTruthy()
		expect(() => fromRows([{ name, value: 'x' }])).toThrow()
	}
})
test('en-têtes : un collage « Nom: valeur » est réparti en lignes', () => {
	expect(pastedRows('A: 1\r\nLien: http://x:80\n')).toEqual([{ name: 'A', value: '1' }, { name: 'Lien', value: 'http://x:80' }])
	for (const text of ['Origine', '', 'A: 1\nautre']) expect(pastedRows(text)).toBeNull()
})
test("une copie laisse de côté ce qui ne valait que pour le premier envoi", () => {
	const headers = { 'Nats-Stream': ['S'], 'Nats-Msg-Id': ['1'], 'Nats-Rollup': ['all'], 'Nats-Expected-Last-Sequence': ['4'], 'Nats-TTL': ['1h'], Origine: ['caisse'] }
	expect(copiedHeaders(headers)).toEqual({ 'Nats-TTL': ['1h'], Origine: ['caisse'] })
	expect(Object.keys(ownHeaders(headers))).not.toContain('Nats-Stream')
	expect(ownHeaders(headers)).toHaveProperty('Nats-Msg-Id')
	expect(copiedHeaders(null)).toEqual({})
})
