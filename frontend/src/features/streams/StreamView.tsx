import { useQuery } from '@tanstack/react-query'
import { Broom, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { streams as api } from '@/api'
import type { Config } from '@/api/types'
import { ConfigForm } from '@/features/config/ConfigForm'
import { streamSections } from '@/features/config/sections'
import { ConsumersPanel } from '@/features/consumers/ConsumersPanel'
import { StreamMessages } from '@/features/messages/StreamMessages'
import { t } from '@/i18n/fr'
import { formatBytes, formatNumber } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Button, css, Header, IconButton, Loaded, Tabs } from '@/ui'
import { PurgeDialog } from './PurgeDialog'
import { useDeleteStream } from './useDeleteStream'

export function StreamView({ conn, name }: { conn: string, name: string }) {
	const query = useQuery({ queryKey: [conn, 'streams', name], queryFn: () => api.get(conn, name) })
	const [purging, setPurging] = useState(false)
	const remove = useDeleteStream(conn)
	const update = useAction((c: Config) => api.update(conn, name, c), { done: t.streams.updated(name), failed: t.streams.updateFailed, refresh: [[conn, 'streams']] })

	return (
		<div className={css.page}>
			<Loaded query={query}>{stream => (
				<>
					<Header title={name} subtitle={t.streams.summary(formatNumber(stream.state.messages), formatBytes(stream.state.bytes), stream.state.consumer_count)}>
						{stream.config.deny_purge
							? <IconButton danger icon={Broom} label={t.streams.purge} reason={t.streams.purgeDenied} />
							: <Button icon={Broom} onClick={() => setPurging(true)}>{t.streams.purge}</Button>}
						<Button variant="danger" icon={Trash2} onClick={() => void remove(stream)}>{t.streams.remove}</Button>
					</Header>
					<Tabs tabs={[
						{ id: 'messages', label: t.streams.messages, content: <StreamMessages conn={conn} stream={stream} /> },
						{ id: 'consumers', label: t.streams.consumers, content: <ConsumersPanel conn={conn} stream={name} /> },
						{ id: 'config', label: t.common.config, content: (
							// une configuration modifiée côté serveur recharge le formulaire
							<ConfigForm key={JSON.stringify(stream.config)} title={t.common.config} sections={streamSections} initial={stream.config} editing required="name" busy={update.isPending} onSave={c => update.mutate(c)} />
						) },
					]} />
					{purging && <PurgeDialog conn={conn} stream={name} onClose={() => setPurging(false)} />}
				</>
			)}</Loaded>
		</div>
	)
}
