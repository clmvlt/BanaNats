import { useEffect, useRef, useState } from 'react'
import { streams as api } from '@/api'
import type { HeaderRow } from '@/lib/headers'
import { addFollowed, keepKnown, progressOf, updateCursors, type Cursors, type Followed } from './follow'

const EVERY = 1000
/** Au-delà, la valeur est trop courante pour être suivie : la lecture s'arrête. */
export const MAX_FOLLOWED = 2000

interface State { rows: Followed[], cursors: Cursors, /** Tout a été lu au moins une fois. */ ready: boolean, full: boolean, error?: unknown }
const START: State = { rows: [], cursors: new Map(), ready: false, full: false }

/**
 * Cherche un en-tête dans tous les streams, puis y ajoute les messages qui arrivent.
 * NATS n'indexe pas les en-têtes : les streams sont lus une fois en entier, puis seulement leur suite.
 */
export function useFollow(conn: string, { name, value }: HeaderRow, enabled: boolean) {
	const [state, setState] = useState(START)
	// la lecture reprend où elle en était quand l'onglet est de nouveau affiché
	const current = useRef(state)
	const [run, setRun] = useState(0)

	useEffect(() => {
		if (!enabled) return
		const stop = new AbortController()
		let timer: ReturnType<typeof setTimeout>
		const update = (change: Partial<State>) => {
			if (stop.signal.aborted) return
			current.current = { ...current.current, ...change }
			setState(current.current)
		}

		const readStream = async (stream: string) => {
			for (;;) {
				const cursor = current.current.cursors.get(stream)
				if (stop.signal.aborted || current.current.full || !cursor || cursor.next > cursor.last) return
				const page = await api.follow(conn, stream, name, value, cursor.next, stop.signal)
				if (stop.signal.aborted) return
				const rows = page.messages.length ? addFollowed(current.current.rows, page.messages.map(m => ({ ...m, stream }))) : current.current.rows
				update({ rows, full: rows.length >= MAX_FOLLOWED, cursors: new Map(current.current.cursors).set(stream, { ...cursor, next: page.next, last: Math.max(cursor.last, page.next - 1) }) })
			}
		}
		const read = async () => {
			const { rows, cursors: before } = current.current
			const cursors = updateCursors(before, await api.list(conn, stop.signal))
			const waiting = [...cursors].filter(([, c]) => c.next <= c.last).map(([stream]) => stream)
			const kept = keepKnown(rows, before, cursors)
			// au repos, rien ne change : on évite de redessiner la liste chaque seconde
			if (waiting.length || kept.length !== rows.length || cursors.size !== before.size || current.current.error !== undefined) {
				update({ rows: kept.length === rows.length ? rows : kept, cursors, error: undefined })
			}
			for (const stream of waiting) await readStream(stream)
			if (!current.current.ready) update({ ready: true })
		}
		const loop = async () => {
			await read().catch((error: unknown) => update({ error }))
			if (!stop.signal.aborted && !current.current.full) timer = setTimeout(loop, EVERY)
		}
		if (!current.current.full) void loop()
		return () => { stop.abort(); clearTimeout(timer) }
	}, [conn, name, value, enabled, run])

	const restart = () => { current.current = START; setState(START); setRun(n => n + 1) }
	return { ...state, progress: progressOf(state.cursors), restart }
}
