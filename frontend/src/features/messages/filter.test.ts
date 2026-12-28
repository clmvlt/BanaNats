import { expect, test } from 'vitest'
import type { Message } from '@/api/types'
import { addArrivals, nextCursor, pageRequest, sortPage, type From } from './filter'

const page = (...seqs: number[]) => seqs.map(seq_num => ({ seq_num }) as Message)
const last: From = { kind: 'last' }

test('du plus récent au plus ancien', () => {
	expect(pageRequest(last, [], 3, null)).toEqual({ subjects: [], interval: -3, startSeq: undefined })
	const sorted = sortPage(page(8, 9, 10), last)
	expect(sorted.map(m => m.seq_num)).toEqual([10, 9, 8])
	expect(nextCursor(sorted, last, 3)).toBe(7)
	expect(nextCursor(page(3, 2, 1), last, 3)).toBeUndefined()
	expect(nextCursor(page(5, 4), last, 3)).toBeUndefined()
})
test('dans l’ordre depuis une séquence ou une date', () => {
	const from: From = { kind: 'date', date: '2026-01-01T00:00:00Z' }
	expect(pageRequest(from, ['a'], 2, null)).toEqual({ subjects: ['a'], interval: 2, startTime: from.date })
	expect(pageRequest(from, ['a'], 2, 12)).toEqual({ subjects: ['a'], interval: 2, startSeq: 12 })
	expect(pageRequest({ kind: 'seq', seq: 5 }, [], 2, null)).toEqual({ subjects: [], interval: 2, startSeq: 5 })
	expect(nextCursor(page(10, 11), from, 2)).toBe(12)
})
test('les messages arrivés rejoignent le bon bout de la liste', () => {
	const seqs = (pages: Message[][]) => pages.map(p => p.map(m => m.seq_num))
	expect(seqs(addArrivals([page(5, 4), page(3, 2)], page(6, 7), last))).toEqual([[7, 6, 5, 4], [3, 2]])
	expect(seqs(addArrivals([[]], page(1), last))).toEqual([[1]])
	expect(seqs(addArrivals([page(1, 2), page(3)], page(4, 5), { kind: 'seq', seq: 1 }))).toEqual([[1, 2], [3, 4, 5]])
})
test('une liste trop longue perd ses plus anciens messages, sans trou', () => {
	const seqs = (pages: Message[][]) => pages.map(p => p.map(m => m.seq_num))
	expect(seqs(addArrivals([page(5, 4), page(3, 2)], page(6), last, 4))).toEqual([[6, 5, 4]])
	expect(seqs(addArrivals([page(5, 4, 3)], page(6, 7), last, 4))).toEqual([[7, 6, 5, 4]])
})
