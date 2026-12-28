import { streams as api } from '@/api'
import type { StreamConfig } from '@/api/types'
import { t } from '@/i18n/fr'
import { log } from '@/lib/log'
import { useAction } from '@/lib/query'
import { confirm } from '@/ui'
import { toast } from '@/ui/toast'

/** Limite de l'API pour un appel. */
const BATCH = 1000

export const deleteDenied = (config: StreamConfig) =>
	config.sealed ? t.messages.sealed : config.deny_delete ? t.messages.removeDenied : undefined

export function useDeleteMessages(conn: string, stream: string, onDeleted: (seqs: number[]) => void) {
	const action = useAction(async (seqs: number[]) => {
		const deleted: number[] = [], failed: { seq: number, error: string }[] = []
		for (let i = 0; i < seqs.length; i += BATCH) {
			const result = await api.deleteMessages(conn, stream, seqs.slice(i, i + BATCH))
			deleted.push(...result.deleted)
			failed.push(...result.failed)
		}
		return { deleted, failed }
	}, {
		done: r => r.deleted.length ? t.messages.removed(r.deleted.length) : undefined,
		failed: t.messages.removeFailed,
		refresh: [[conn, 'streams']],
		onSuccess: ({ deleted, failed }) => {
			onDeleted(deleted)
			if (!failed.length) return
			toast('error', t.messages.removePartial(failed.length), failed[0].error)
			for (const f of failed) log('error', t.messages.detail(f.seq), f.error)
		},
	})
	const ask = async (seqs: number[]) => {
		if (!seqs.length) return
		const title = seqs.length > 1 ? t.messages.removeMany(seqs.length) : t.messages.remove
		if (await confirm({ title, body: t.messages.removeBody(seqs.length, stream), action: title })) action.mutate(seqs)
	}
	return { ask, busy: action.isPending }
}
