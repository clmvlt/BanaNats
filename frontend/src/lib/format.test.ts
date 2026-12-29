import { expect, test } from 'vitest'
import { dateKey, formatDate, splitBytes, splitDuration } from './format'

test('une durée garde la plus grande unité entière', () => {
	expect(splitDuration(86400e9)).toEqual({ value: 1, unit: 'j' })
	expect(splitDuration(90e9)).toEqual({ value: 90, unit: 's' })
	expect(splitDuration(1.5e9)).toEqual({ value: 1500, unit: 'ms' })
})
test('une taille garde la plus grande unité entière', () => {
	expect(splitBytes(1536)).toEqual({ value: 1536, unit: 'o' })
	expect(splitBytes(2 * 1024 ** 2)).toEqual({ value: 2, unit: 'Mio' })
})
test('la date zéro de Go est vide', () => expect(formatDate('0001-01-01T00:00:00Z')).toBe('–'))

test('les dates de Go se trient à la nanoseconde, quelle que soit la longueur de la fraction', () => {
	const dates = ['2026-01-01T00:00:00.120000005Z', '2026-01-01T00:00:01Z', '2026-01-01T00:00:00.12Z', '2026-01-01T00:00:00Z']
	expect([...dates].sort((a, b) => dateKey(a).localeCompare(dateKey(b), 'fr', { numeric: true }))).toEqual([dates[3], dates[2], dates[0], dates[1]])
})
