import { connections as api } from '@/api'
import type { Connection } from '@/api/types'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { confirm } from '@/ui'

/** Les onglets de la connexion se ferment seuls quand elle quitte la liste (voir App). */
export function useDeleteConnection() {
	const action = useAction((id: string) => api.remove(id), { done: t.connections.removed, failed: t.connections.removeFailed, refresh: [['connections']] })
	return async (c: Connection) => {
		if (await confirm({ title: t.connections.remove, body: t.connections.removeBody(c.name), action: t.connections.remove })) action.mutate(c.id)
	}
}
