import { useQuery } from '@tanstack/react-query'
import { Broom, Database, Plus, RefreshCw, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { streams as api } from '@/api'
import type { StreamInfo } from '@/api/types'
import { openTab } from '@/app/tabs'
import { ConfigForm } from '@/features/config/ConfigForm'
import { newStream, streamSections } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { formatBytes, formatDate, formatNumber } from '@/lib/format'
import { useSaved } from '@/lib/prefs'
import { useAction } from '@/lib/query'
import { Button, css, Empty, Header, IconButton, Loaded, SearchInput, Split, SwitchField } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { PurgeDialog } from './PurgeDialog'
import { useDeleteStream } from './useDeleteStream'

/** Les buckets KV et object store sont des streams : ils ont leur propre écran. */
const isInternal = (name: string) => /^(KV|OBJ)_/.test(name)

export function StreamsView({ conn }: { conn: string }) {
	const query = useQuery({ queryKey: [conn, 'streams'], queryFn: () => api.list(conn) })
	const [search, setSearch] = useState('')
	const [internal, setInternal] = useSaved('streams.internal', false)
	const [creating, setCreating] = useState(false)
	const [purging, setPurging] = useState<StreamInfo | null>(null)
	const remove = useDeleteStream(conn)
	const create = useAction(api.create.bind(null, conn), {
		done: s => t.streams.created(s.config.name), failed: t.streams.createFailed, refresh: [[conn, 'streams']],
		onSuccess: s => { setCreating(false); openTab('stream', conn, s.config.name) },
	})

	const rows = useMemo(() => {
		const wanted = search.trim().toLowerCase()
		return (query.data ?? []).filter(s => (internal || !isInternal(s.config.name))
			&& (!wanted || [s.config.name, ...(s.config.subjects ?? [])].some(v => v.toLowerCase().includes(wanted))))
	}, [query.data, search, internal])

	const columns: Column<StreamInfo>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(140px, 1.4fr)', sort: s => s.config.name, render: s => <strong>{s.config.name}</strong> },
		{ id: 'subjects', label: t.fields.subjects, width: 'minmax(120px, 2fr)', render: s => <span className={css.mono} title={s.config.subjects?.join('\n')}>{s.config.subjects?.join(', ') || '–'}</span> },
		{ id: 'messages', label: t.streams.messages, width: '100px', right: true, sort: s => s.state.messages, render: s => formatNumber(s.state.messages) },
		{ id: 'bytes', label: t.common.size, width: '90px', right: true, sort: s => s.state.bytes, render: s => formatBytes(s.state.bytes) },
		{ id: 'consumers', label: t.streams.consumers, width: '90px', right: true, sort: s => s.state.consumer_count, render: s => formatNumber(s.state.consumer_count) },
		{ id: 'last', label: t.streams.lastMessage, width: '150px', sort: s => s.state.last_ts, render: s => formatDate(s.state.last_ts) },
		{ id: 'actions', label: '', width: '66px', render: s => (
			<RowActions>
				<IconButton danger icon={Broom} label={t.streams.purge} reason={s.config.deny_purge ? t.streams.purgeDenied : undefined} onClick={() => setPurging(s)} />
				<IconButton danger icon={Trash2} label={t.streams.remove} onClick={() => void remove(s)} />
			</RowActions>
		) },
	]

	return (
		<Split id="streams" detail={creating && (
			<ConfigForm title={t.streams.create} sections={streamSections} initial={newStream} editing={false} required="name" busy={create.isPending} onSave={c => create.mutate(c)} onClose={() => setCreating(false)} />
		)}>
			<Header title={t.streams.title} subtitle={t.streams.subtitle}>
				<Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>{t.streams.create}</Button>
			</Header>
			<div className={css.toolbar}>
				<SearchInput value={search} onChange={setSearch} />
				<SwitchField label={t.streams.showInternal} checked={internal} onChange={setInternal} />
				<span className={css.spacer} />
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<Loaded query={query}>{() => (
				<DataTable label={t.streams.title} columns={columns} rows={rows} rowKey={s => s.config.name} onActivate={s => openTab('stream', conn, s.config.name)}
					empty={<Empty icon={Database}><p>{search ? t.common.noMatch : t.streams.empty}</p></Empty>} />
			)}</Loaded>
			{purging && <PurgeDialog conn={conn} stream={purging.config.name} onClose={() => setPurging(null)} />}
		</Split>
	)
}
