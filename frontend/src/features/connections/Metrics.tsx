import { Users } from 'lucide-react'
import { t } from '@/i18n/fr'
import { formatBytes, formatNumber } from '@/lib/format'
import { css, Empty } from '@/ui'
import { DataTable, type Column } from '@/ui/DataTable'

const m = t.metrics
type Data = Record<string, unknown>
const num = (v: unknown) => typeof v === 'number' ? v : undefined
const str = (v: unknown) => v == null || v === '' ? '–' : String(v)
const child = (v: unknown, key: string): Data => ((v as Data | undefined)?.[key] ?? {}) as Data

function Stat({ label, value, detail }: { label: string, value: string, detail?: string }) {
	return <div className={css.stat}><span>{label}</span><strong>{value}</strong>{detail && <small>{detail}</small>}</div>
}

export function ServerStats({ varz }: { varz: Data }) {
	const rate = (key: string, format: (n: number | undefined) => string) => {
		const value = num(varz[`rate_${key}_sec`])
		return value === undefined ? undefined : `${format(value)}${m.perSecond}`
	}
	const js = child(varz, 'jetstream')
	const stats = child(js, 'stats'), limits = child(js, 'config')
	const ratio = (used: unknown, max: unknown) => ({ value: formatBytes(num(used)), detail: num(max) ? `/ ${formatBytes(num(max))}` : undefined })
	return (
		<div className={css.panelBody}>
			<dl className={css.props}>
				<dt>{m.serverName}</dt><dd>{str(varz.server_name)}</dd>
				<dt>{m.version}</dt><dd>{str(varz.version)}</dd>
				<dt>{m.uptime}</dt><dd>{str(varz.uptime)}</dd>
			</dl>
			<div className={css.stats}>
				<Stat label={m.inMsgs} value={formatNumber(num(varz.in_msgs))} detail={rate('in_msgs', formatNumber)} />
				<Stat label={m.outMsgs} value={formatNumber(num(varz.out_msgs))} detail={rate('out_msgs', formatNumber)} />
				<Stat label={m.inBytes} value={formatBytes(num(varz.in_bytes))} detail={rate('in_bytes', formatBytes)} />
				<Stat label={m.outBytes} value={formatBytes(num(varz.out_bytes))} detail={rate('out_bytes', formatBytes)} />
				<Stat label={m.clients} value={formatNumber(num(varz.connections))} />
				<Stat label={m.subscriptions} value={formatNumber(num(varz.subscriptions))} />
				<Stat label={m.slow} value={formatNumber(num(varz.slow_consumers))} />
				<Stat label={m.cpu} value={`${formatNumber(num(varz.cpu))} %`} />
				<Stat label={m.memory} value={formatBytes(num(varz.mem))} />
				{'stats' in js && <>
					<Stat label={m.storage} {...ratio(stats.storage, limits.max_storage)} />
					<Stat label={m.jsMemory} {...ratio(stats.memory, limits.max_memory)} />
					<Stat label={m.apiErrors} value={formatNumber(num(child(stats, 'api').errors))} />
				</>}
			</div>
		</div>
	)
}

const columns: Column<Data>[] = [
	{ id: 'name', label: m.clientName, width: 'minmax(130px, 1.5fr)', sort: c => str(c.name), render: c => str(c.name) },
	{ id: 'address', label: m.address, width: '150px', sort: c => `${str(c.ip)}:${str(c.port)}`, render: c => <span className={css.mono}>{str(c.ip)}:{str(c.port)}</span> },
	{ id: 'lang', label: m.language, width: '110px', sort: c => `${str(c.lang)} ${String(c.version ?? '')}`, render: c => `${str(c.lang)} ${c.version ? String(c.version) : ''}` },
	{ id: 'subs', label: m.subscriptions, width: '100px', right: true, sort: c => num(c.subscriptions) ?? 0, render: c => formatNumber(num(c.subscriptions)) },
	{ id: 'in', label: m.inMsgs, width: '120px', right: true, sort: c => num(c.in_msgs) ?? 0, render: c => formatNumber(num(c.in_msgs)) },
	{ id: 'out', label: m.outMsgs, width: '130px', right: true, sort: c => num(c.out_msgs) ?? 0, render: c => formatNumber(num(c.out_msgs)) },
	{ id: 'idle', label: m.idle, width: '100px', right: true, render: c => str(c.idle) },
]
export function ClientsTable({ connz }: { connz: Data }) {
	return <DataTable label={t.connections.clients} columns={columns} rows={(connz.connections ?? []) as Data[]} rowKey={c => String(c.cid)} empty={<Empty icon={Users}><p>{m.noClients}</p></Empty>} />
}
