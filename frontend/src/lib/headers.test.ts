import { expect, test } from 'vitest'
import { copiedHeaders, ownHeaders, parseHeaders, showHeaders } from './headers'

test('en-têtes : aller-retour, valeurs multiples et deux-points dans la valeur', () => {
	const headers = { A: ['1', '2'], Lien: ['http://x:80'] }
	expect(parseHeaders(showHeaders(headers))).toEqual(headers)
	expect(parseHeaders('\n  ')).toEqual({})
	for (const bad of ['sans deux-points', ': vide', 'nom espace: x']) expect(() => parseHeaders(bad)).toThrow()
})
test("une copie laisse de côté ce qui ne valait que pour le premier envoi", () => {
	const headers = { 'Nats-Stream': ['S'], 'Nats-Msg-Id': ['1'], 'Nats-Rollup': ['all'], 'Nats-Expected-Last-Sequence': ['4'], 'Nats-TTL': ['1h'], Origine: ['caisse'] }
	expect(copiedHeaders(headers)).toEqual({ 'Nats-TTL': ['1h'], Origine: ['caisse'] })
	expect(Object.keys(ownHeaders(headers))).not.toContain('Nats-Stream')
	expect(ownHeaders(headers)).toHaveProperty('Nats-Msg-Id')
	expect(copiedHeaders(null)).toEqual({})
})
