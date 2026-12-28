import { useQuery } from '@tanstack/react-query'
import { Gauge, Trash2 } from 'lucide-react'
import { useEffect } from 'react'
import { connections as api } from '@/api'
import type { Connection } from '@/api/types'
import { useTabActive } from '@/app/active'
import { t } from '@/i18n/fr'
import { link, useSession } from '@/lib/socket'
import { Badge, Button, css, Empty, Header, Loaded, Loading, Tabs } from '@/ui'
import { ConnectionForm } from './ConnectionForm'
import { ClientsTable, ServerStats } from './Metrics'
import { metricsSource } from './model'
import { useDeleteConnection } from './useDeleteConnection'

export function ConnectionView({ id }: { id: string }) {
	const query = useQuery({ queryKey: ['connections'], queryFn: api.list })
	return <div className={css.page}><Loaded query={query}>{list => {
		const connection = list.find(c => c.id === id)
		return connection ? <Details connection={connection} /> : <Loading />
	}}</Loaded></div>
}

function Details({ connection }: { connection: Connection }) {
	const { id } = connection
	const { status, error, metrics, metricsError } = useSession(id)
	const remove = useDeleteConnection()
	const visible = useTabActive()
	const wanted = visible && metricsSource(connection) !== 'none'

	// le serveur n'est interrogé que pendant que l'écran est affiché
	useEffect(() => {
		if (!wanted) return
		const live = link(id)
		live.setMetrics(true)
		return () => live.setMetrics(false)
	}, [id, wanted])

	const withMetrics = (render: (m: NonNullable<typeof metrics>) => React.ReactNode) =>
		metricsSource(connection) === 'none' ? <Empty title={t.connections.metrics} icon={Gauge}><p>{t.connections.noMetrics}</p></Empty>
			: metricsError ? <Empty title={t.connections.metricsFailed} icon={Gauge}><p>{metricsError}</p></Empty>
				: metrics?.varz ? render(metrics) : <Empty title={t.connections.waitingMetrics} icon={Gauge} />

	return (
		<>
			<Header title={connection.name} subtitle={connection.hosts?.join(', ')}>
				<Badge tone={status === 'connected' ? 'ok' : 'warn'}>{t.status[status]}</Badge>
				<Button variant="danger" icon={Trash2} onClick={() => void remove(connection)}>{t.connections.remove}</Button>
			</Header>
			{error && <p className={css.note}>{error}</p>}
			<Tabs tabs={[
				{ id: 'settings', label: t.connections.settings, content: <ConnectionForm connection={connection} /> },
				{ id: 'server', label: t.connections.server, content: withMetrics(m => <ServerStats varz={m.varz ?? {}} />) },
				{ id: 'clients', label: t.connections.clients, content: withMetrics(m => <ClientsTable connz={m.connz ?? {}} />) },
			]} />
		</>
	)
}
