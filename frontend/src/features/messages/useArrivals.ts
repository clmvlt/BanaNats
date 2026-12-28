import type { InfiniteData } from '@tanstack/react-query'
import { useEffect } from 'react'
import { streams as api } from '@/api'
import type { Message } from '@/api/types'
import { queryClient } from '@/lib/query'
import { addArrivals, isBackward, pageRequest, sortPage, type From } from './filter'

type Pages = InfiniteData<Message[], number | null>
const EVERY = 1000
/** Au-delà de ce nombre par lecture, on saute directement aux plus récents. */
const BURST = 500

interface Options { conn: string, stream: string, queryKey: unknown[], filter: { subjects: string[], from: From }, pageSize: number, enabled: boolean }

/** Ajoute à la liste les messages qui arrivent dans le stream, sans relire ceux déjà affichés. */
export function useArrivals({ conn, stream, queryKey, filter, pageSize, enabled }: Options) {
	const key = JSON.stringify(queryKey)
	useEffect(() => {
		if (!enabled) return
		const queryKey = JSON.parse(key) as unknown[]
		const { subjects, from } = filter
		const stop = new AbortController()
		let timer: ReturnType<typeof setTimeout>

		const read = async () => {
			const before = queryClient.getQueryData<Pages>(queryKey)
			if (!before || queryClient.isFetching({ queryKey, exact: true })) return
			const latest = async () => [sortPage(await api.messages(conn, stream, pageRequest(from, subjects, pageSize, null), stop.signal), from)]
			const rows = before.pages.flat()
			let pages: Message[][]
			if (!rows.length) {
				pages = await latest()
				if (!pages[0].length) return
			} else {
				const newest = isBackward(from) ? rows[0] : rows[rows.length - 1]
				const arrivals = await api.messages(conn, stream, { subjects, interval: BURST, startSeq: newest.seq_num + 1 }, stop.signal)
				if (!arrivals.length) return
				pages = isBackward(from) && arrivals.length === BURST ? await latest() : addArrivals(before.pages, arrivals, from)
			}
			// la liste a changé pendant la lecture (suppression, page suivante) : on recommencera
			if (stop.signal.aborted || queryClient.getQueryData(queryKey) !== before || queryClient.isFetching({ queryKey, exact: true })) return
			queryClient.setQueryData<Pages>(queryKey, { pages, pageParams: before.pageParams.slice(0, pages.length) })
			void queryClient.invalidateQueries({ queryKey: [conn, 'streams', stream], exact: true })
		}
		const loop = async () => {
			// une coupure est déjà signalée par l'état de la connexion
			await read().catch(() => undefined)
			if (!stop.signal.aborted) timer = setTimeout(loop, EVERY)
		}
		timer = setTimeout(loop, EVERY)
		return () => { stop.abort(); clearTimeout(timer) }
	}, [conn, stream, key, filter, pageSize, enabled])
}
