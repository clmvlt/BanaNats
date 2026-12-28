import { objects as api } from '@/api'
import { closeTabs } from '@/app/tabs'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { confirm } from '@/ui'

export function useDeleteStore(conn: string) {
	const action = useAction((name: string) => api.remove(conn, name), {
		done: (_, name) => t.kv.removed(name), failed: t.kv.removeFailed, refresh: [[conn, 'objects'], [conn, 'streams']],
		onSuccess: (_, name) => closeTabs(tab => tab.conn === conn && tab.kind === 'store' && tab.name === name),
	})
	return async (name: string) => {
		if (await confirm({ title: t.kv.remove, body: t.objects.removeBody(name), action: t.kv.remove, typeName: name })) action.mutate(name)
	}
}
