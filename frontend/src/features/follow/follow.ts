import type { Message, StreamInfo } from '@/api/types'
import { dateKey } from '@/lib/format'
import type { HeaderRow } from '@/lib/headers'

/** Message suivi : les séquences n'identifient un message que dans leur stream. */
export interface Followed extends Message { stream: string }

/** Lecture d'un stream ; `next` est la première séquence qui n'a pas encore été lue. */
export interface Cursor { created: string, next: number, first: number, last: number }
export type Cursors = ReadonlyMap<string, Cursor>

export const keyOf = (m: Followed) => `${m.stream} ${m.seq_num}`

/** Un nom d'en-tête ne contient jamais de deux-points : le premier sépare le nom de la valeur. */
export const followName = ({ name, value }: HeaderRow) => `${name}: ${value}`
export function parseFollow(text: string): HeaderRow {
	const i = text.indexOf(':')
	return { name: text.slice(0, i), value: text.slice(i + 2) }
}

/** Les buckets KV et object store sont des streams, mais ne contiennent pas de messages à suivre. */
export const isInternal = (name: string) => /^(KV|OBJ)_/.test(name)

/** Met les lectures à jour d'après les streams du serveur ; un stream recréé repart du début. */
export function updateCursors(before: Cursors, streams: StreamInfo[]): Cursors {
	return new Map(streams.filter(s => !isInternal(s.config.name)).map(({ config, created, state }) => {
		const old = before.get(config.name)
		const next = old?.created === created ? old.next : 1
		return [config.name, { created, next: Math.max(next, state.first_seq), first: old?.created === created ? old.first : state.first_seq, last: state.last_seq }]
	}))
}

/** Messages des streams toujours présents : ceux d'un stream supprimé ou recréé disparaissent. */
export const keepKnown = (rows: Followed[], before: Cursors, after: Cursors) =>
	rows.filter(m => after.has(m.stream) && after.get(m.stream)!.created === before.get(m.stream)?.created)

/** Du plus ancien au plus récent, pour lire le parcours d'un stream à l'autre. */
export function addFollowed(rows: Followed[], added: Followed[]): Followed[] {
	const known = new Set(rows.map(keyOf))
	return [...rows, ...added.filter(m => !known.has(keyOf(m)))].sort((a, b) =>
		dateKey(a.received_at).localeCompare(dateKey(b.received_at), 'fr', { numeric: true }) || a.stream.localeCompare(b.stream) || a.seq_num - b.seq_num)
}

/** Part déjà lue de l'ensemble des streams, de 0 à 1. */
export function progressOf(cursors: Cursors): number {
	let read = 0, total = 0
	for (const { first, next, last } of cursors.values()) {
		total += Math.max(0, last - first + 1)
		read += Math.max(0, Math.min(next, last + 1) - first)
	}
	return total ? read / total : 1
}
