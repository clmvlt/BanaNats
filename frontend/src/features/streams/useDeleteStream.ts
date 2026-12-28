import { streams as api } from '@/api'
import type { StreamInfo } from '@/api/types'
import { closeTabs } from '@/app/tabs'
import { t } from '@/i18n/fr'
import { formatNumber } from '@/lib/format'
import { useAction } from '@/lib/query'
import { confirm } from '@/ui'

export function useDeleteStream(conn: string) {
	const action = useAction((name: string) => api.remove(conn, name), {
		done: (_, name) => t.streams.removed(name), failed: t.streams.removeFailed, refresh: [[conn, 'streams']],
		onSuccess: (_, name) => closeTabs(tab => tab.conn === conn && tab.kind === 'stream' && tab.name === name),
	})
	return async (stream: StreamInfo) => {
		const name = stream.config.name
		if (await confirm({ title: t.streams.remove, body: t.streams.removeBody(name, formatNumber(stream.state.messages)), action: t.streams.remove, typeName: name })) action.mutate(name)
	}
}
