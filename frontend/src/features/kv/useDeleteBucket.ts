import { kv as api } from '@/api'
import { closeTabs } from '@/app/tabs'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { confirm } from '@/ui'

export function useDeleteBucket(conn: string) {
	const action = useAction((name: string) => api.remove(conn, name), {
		done: (_, name) => t.kv.removed(name), failed: t.kv.removeFailed, refresh: [[conn, 'kv'], [conn, 'streams']],
		onSuccess: (_, name) => closeTabs(tab => tab.conn === conn && tab.kind === 'bucket' && tab.name === name),
	})
	return async (name: string) => {
		if (await confirm({ title: t.kv.remove, body: t.kv.removeBody(name), action: t.kv.remove, typeName: name })) action.mutate(name)
	}
}
