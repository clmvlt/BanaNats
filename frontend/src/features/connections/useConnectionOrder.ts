import type { Connection } from '@/api/types'
import { useSaved } from '@/lib/prefs'
import { moveId, orderConnections } from './model'

const NONE: string[] = []

/** Connexions dans l'ordre de l'utilisateur ; par nom tant qu'il n'a rien déplacé. */
export function useConnectionOrder(connections: Connection[]) {
	const [order, setOrder] = useSaved('connections.order', NONE)
	const ordered = orderConnections(connections, order)
	const move = (id: string, index: number) => {
		const ids = ordered.map(c => c.id)
		if (index >= 0 && index < ids.length && index !== ids.indexOf(id)) setOrder(moveId(ids, id, index))
	}
	return { ordered, move }
}
