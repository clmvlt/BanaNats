import { useQuery } from '@tanstack/react-query'
import { Pause, Play, Plus, RefreshCw, Trash2, Users } from 'lucide-react'
import { useState } from 'react'
import { consumers as api } from '@/api'
import type { Config, ConsumerInfo } from '@/api/types'
import { ConfigForm } from '@/features/config/ConfigForm'
import { consumerSections, newConsumer } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { formatNumber } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Badge, Button, confirm, css, Dialog, Empty, Field, IconButton, Input, Loaded, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'

const NEW = Symbol('new')

export function ConsumersPanel({ conn, stream }: { conn: string, stream: string }) {
	const key = [conn, 'streams', stream, 'consumers']
	const query = useQuery({ queryKey: key, queryFn: () => api.list(conn, stream) })
	const [selected, setSelected] = useState<string | typeof NEW | null>(null)
	const [pausing, setPausing] = useState<string | null>(null)
	// le nombre de consumers apparaît aussi dans la fiche et la liste des streams
	const refresh = [[conn, 'streams']]

	const save = useAction((c: Config) => selected === NEW ? api.create(conn, stream, c) : api.update(conn, stream, selected as string, c), {
		done: c => t.consumers.saved(c.name), failed: t.consumers.saveFailed, refresh, onSuccess: c => setSelected(c.name),
	})
	const removeAction = useAction((name: string) => api.remove(conn, stream, name), {
		done: (_, name) => t.consumers.removed(name), failed: t.consumers.removeFailed, refresh,
		onSuccess: (_, name) => setSelected(s => s === name ? null : s),
	})
	const resume = useAction((name: string) => api.resume(conn, stream, name), { done: c => t.consumers.resumed(c.name), failed: t.consumers.resumeFailed, refresh })
	const pause = useAction((v: { name: string, until: string }) => api.pause(conn, stream, v.name, v.until), {
		done: c => t.consumers.paused(c.name), failed: t.consumers.pauseFailed, refresh, onSuccess: () => setPausing(null),
	})
	const remove = async (name: string) => {
		if (await confirm({ title: t.consumers.remove, body: t.consumers.removeBody(name), action: t.consumers.remove })) removeAction.mutate(name)
	}

	const columns: Column<ConsumerInfo>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(120px, 1.4fr)', sort: c => c.name, render: c => <strong>{c.name}</strong> },
		{ id: 'state', label: t.common.state, width: '80px', sort: c => c.paused ? 1 : 0, render: c => c.paused ? <Badge tone="warn">{t.consumers.isPaused}</Badge> : <Badge tone="ok">{t.consumers.isActive}</Badge> },
		{ id: 'type', label: t.consumers.type, width: '70px', sort: c => c.config.deliver_subject ? 'push' : 'pull', render: c => <Badge>{c.config.deliver_subject ? 'push' : 'pull'}</Badge> },
		{ id: 'filter', label: t.consumers.filter, width: 'minmax(100px, 1.4fr)', sort: c => c.config.filter_subject || c.config.filter_subjects?.join(', ') || '>', render: c => <span className={css.mono}>{c.config.filter_subject || c.config.filter_subjects?.join(', ') || '>'}</span> },
		{ id: 'pending', label: t.consumers.pending, width: '90px', right: true, sort: c => c.num_pending, render: c => formatNumber(c.num_pending) },
		{ id: 'ack', label: t.consumers.ackPending, width: '110px', right: true, sort: c => c.num_ack_pending, render: c => formatNumber(c.num_ack_pending) },
		{ id: 'redelivered', label: t.consumers.redelivered, width: '100px', right: true, sort: c => c.num_redelivered, render: c => formatNumber(c.num_redelivered) },
		{ id: 'actions', label: '', width: '66px', render: c => (
			<RowActions>
				{c.paused
					? <IconButton icon={Play} label={t.consumers.resume} onClick={() => resume.mutate(c.name)} />
					: <IconButton icon={Pause} label={t.consumers.pause} onClick={() => setPausing(c.name)} />}
				<IconButton danger icon={Trash2} label={t.consumers.remove} onClick={() => void remove(c.name)} />
			</RowActions>
		) },
	]
	const current = typeof selected === 'string' ? query.data?.find(c => c.name === selected) : undefined

	return (
		<Split id="consumers" detail={selected === NEW
			? <ConfigForm key="new" title={t.consumers.create} sections={consumerSections} initial={newConsumer} editing={false} required="durable_name" busy={save.isPending} onSave={c => save.mutate(c)} onClose={() => setSelected(null)} />
			: current && <ConfigForm key={current.name + JSON.stringify(current.config)} title={current.name} sections={consumerSections} initial={{ ...current.config, name: current.name }} editing required="name" busy={save.isPending} onSave={c => save.mutate(c)} onClose={() => setSelected(null)} />}>
			<div className={css.toolbar}>
				<Button variant="primary" icon={Plus} onClick={() => setSelected(NEW)}>{t.consumers.create}</Button>
				<span className={css.spacer} />
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<Loaded query={query}>{rows => (
				<DataTable label={t.streams.consumers} columns={columns} rows={rows} rowKey={c => c.name} activeKey={current?.name} onActivate={c => setSelected(c.name)}
					onDelete={([name]) => void remove(name)} empty={<Empty icon={Users}><p>{t.consumers.empty}</p></Empty>} />
			)}</Loaded>
			{pausing && <PauseDialog name={pausing} busy={pause.isPending} onClose={() => setPausing(null)} onPause={until => pause.mutate({ name: pausing, until })} />}
		</Split>
	)
}

/** Dans une heure, au format local attendu par `datetime-local`. */
function inOneHour() {
	const date = new Date(Date.now() + 3_600_000)
	return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 19)
}

function PauseDialog({ name, busy, onClose, onPause }: { name: string, busy: boolean, onClose: () => void, onPause: (until: string) => void }) {
	const [until, setUntil] = useState(inOneHour)
	const date = new Date(until)
	const valid = !isNaN(date.getTime()) && date > new Date()
	return (
		<Dialog title={t.consumers.pauseTitle(name)} open onClose={onClose}>
			<Field label={t.consumers.pauseUntil} help={t.consumers.pauseHelp}><Input type="datetime-local" step={1} autoFocus value={until} onChange={e => setUntil(e.target.value)} /></Field>
			<div className={css.actions}>
				<Button onClick={onClose}>{t.common.cancel}</Button>
				<Button variant="primary" busy={busy} disabled={!valid} onClick={() => onPause(date.toISOString())}>{t.consumers.pause}</Button>
			</div>
		</Dialog>
	)
}
