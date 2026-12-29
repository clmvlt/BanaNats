import { expect, test } from 'vitest'
import type { StreamInfo } from '@/api/types'
import { addFollowed, followName, keepKnown, parseFollow, progressOf, updateCursors, type Followed } from './follow'

const info = (name: string, first_seq: number, last_seq: number, created = 'c1') => ({ config: { name }, created, state: { first_seq, last_seq } }) as StreamInfo
const message = (stream: string, seq_num: number, received_at: string): Followed => ({ stream, seq_num, received_at, subject: 's', payload: '', headers: null })

test("le nom de l'onglet redonne l'en-tête, même si la valeur contient des deux-points", () => {
	const header = { name: 'header-id', value: 'urn:a: b' }
	expect(parseFollow(followName(header))).toEqual(header)
	expect(parseFollow(followName({ name: 'vide', value: '' }))).toEqual({ name: 'vide', value: '' })
})
test('la lecture reprend où elle en était, sauf pour un stream recréé', () => {
	const before = new Map([['A', { created: 'c1', next: 8, first: 1, last: 7 }], ['B', { created: 'c1', next: 8, first: 1, last: 7 }]])
	const after = updateCursors(before, [info('A', 1, 12), info('B', 1, 2, 'c2'), info('C', 5, 6), info('KV_x', 1, 9)])
	expect([...after].map(([name, c]) => [name, c.next, c.last])).toEqual([['A', 8, 12], ['B', 1, 2], ['C', 5, 6]])
	const date = '2026-01-01T00:00:00Z'
	expect(keepKnown([message('A', 1, date), message('B', 1, date), message('D', 1, date)], before, after).map(m => m.stream)).toEqual(['A'])
})
test("les messages de plusieurs streams se rangent dans l'ordre de réception, sans doublon", () => {
	const a = message('A', 2, '2026-01-01T00:00:00.12Z'), b = message('B', 1, '2026-01-01T00:00:00.120000005Z'), c = message('A', 1, '2026-01-01T00:00:00Z')
	expect(addFollowed([b], [a, c, b])).toEqual([c, a, b])
})
test('la progression couvre tous les streams', () => {
	expect(progressOf(new Map())).toBe(1)
	expect(progressOf(updateCursors(new Map(), [info('A', 0, 0)]))).toBe(1)
	expect(progressOf(new Map([['A', { created: '', first: 11, next: 21, last: 30 }], ['B', { created: '', first: 1, next: 1, last: 20 }]]))).toBe(.25)
})
