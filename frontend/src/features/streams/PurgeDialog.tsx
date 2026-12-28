import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { streams as api, type PurgeOptions } from '@/api'
import { deleteDenied } from '@/features/messages/useDeleteMessages'
import { t } from '@/i18n/fr'
import { formatNumber } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Button, css, Dialog, Input, Loaded } from '@/ui'
import { purgeCount, purgeOptions, type PurgeMode } from './purge'

export function PurgeDialog({ conn, stream, onClose }: { conn: string, stream: string, onClose: () => void }) {
	const query = useQuery({ queryKey: [conn, 'streams', stream], queryFn: () => api.get(conn, stream), staleTime: 0 })
	const [mode, setMode] = useState<PurgeMode>('all')
	const [amount, setAmount] = useState('10')
	const purge = useAction((o: PurgeOptions) => api.purge(conn, stream, o), {
		done: t.streams.purged(stream), failed: t.streams.purgeFailed, refresh: [[conn, 'streams']], onSuccess: onClose,
	})
	const options = purgeOptions(mode, amount)

	return (
		<Dialog title={t.streams.purgeTitle(stream)} open onClose={onClose}>
			<Loaded query={query}>{info => {
				const count = options && purgeCount(info.state.messages, options)
				// effacer les derniers messages passe par leur suppression, que le stream peut interdire
				const denied = deleteDenied(info.config)
				return (
					<>
						<div role="radiogroup" aria-label={t.streams.purgeWhat} className={css.choices}>
							<label className={css.choice}>
								<input type="radio" name="purge" checked={mode === 'all'} onChange={() => setMode('all')} />
								{t.streams.purgeAll}
							</label>
							<div className={css.inline}>
								<label className={css.choice}>
									<input type="radio" name="purge" checked={mode === 'last'} disabled={!!denied} onChange={() => setMode('last')} />
									{t.streams.purgeLast}
								</label>
								<Input style={{ width: 100 }} inputMode="numeric" aria-label={t.streams.purgeLastCount} value={amount} disabled={!!denied}
									onFocus={() => setMode('last')} onChange={e => setAmount(e.target.value.replace(/\D/g, ''))} />
							</div>
							{denied && <span className={css.help}>{denied}</span>}
						</div>
						<p className={css.note} role="status">{count === null ? t.streams.purgeIncomplete : t.streams.purgePreview(formatNumber(count), formatNumber(info.state.messages))}</p>
						<div className={css.actions}>
							<Button onClick={onClose}>{t.common.cancel}</Button>
							<Button variant="primary" busy={purge.isPending} disabled={!options || !count} onClick={() => options && purge.mutate(options)}>{t.streams.purge}</Button>
						</div>
					</>
				)
			}}</Loaded>
		</Dialog>
	)
}
