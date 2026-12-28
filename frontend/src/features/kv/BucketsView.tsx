import { useQuery } from '@tanstack/react-query'
import { KeyRound, Plus, RefreshCw, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { kv as api } from '@/api'
import type { Bucket } from '@/api/types'
import { openTab } from '@/app/tabs'
import { ConfigForm } from '@/features/config/ConfigForm'
import { bucketSections, newBucket } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { formatBytes, formatDuration, formatNumber } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Button, css, Empty, Header, IconButton, Loaded, SearchInput, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { useDeleteBucket } from './useDeleteBucket'

export function BucketsView({ conn }: { conn: string }) {
	const query = useQuery({ queryKey: [conn, 'kv'], queryFn: () => api.list(conn) })
	const [search, setSearch] = useState('')
	const [creating, setCreating] = useState(false)
	const remove = useDeleteBucket(conn)
	const create = useAction(api.create.bind(null, conn), {
		done: b => t.kv.created(b.bucket), failed: t.kv.createFailed, refresh: [[conn, 'kv'], [conn, 'streams']],
		onSuccess: b => { setCreating(false); openTab('bucket', conn, b.bucket) },
	})
	const rows = useMemo(() => (query.data ?? []).filter(b => b.bucket.toLowerCase().includes(search.trim().toLowerCase())), [query.data, search])
	const columns: Column<Bucket>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(140px, 2fr)', sort: b => b.bucket, render: b => <strong>{b.bucket}</strong> },
		{ id: 'values', label: t.kv.keys, width: '90px', right: true, sort: b => b.values, render: b => formatNumber(b.values) },
		{ id: 'history', label: t.kv.history, width: '90px', right: true, sort: b => b.history, render: b => formatNumber(b.history) },
		{ id: 'ttl', label: t.kv.ttl, width: '110px', right: true, sort: b => b.ttl, render: b => formatDuration(b.ttl) },
		{ id: 'bytes', label: t.common.size, width: '90px', right: true, sort: b => b.bytes, render: b => formatBytes(b.bytes) },
		{ id: 'actions', label: '', width: '32px', render: b => <RowActions><IconButton danger icon={Trash2} label={t.kv.remove} onClick={() => void remove(b.bucket)} /></RowActions> },
	]
	return (
		<Split id="buckets" detail={creating && (
			<ConfigForm title={t.kv.create} sections={bucketSections} initial={newBucket} editing={false} required="bucket" busy={create.isPending} onSave={c => create.mutate(c)} onClose={() => setCreating(false)} />
		)}>
			<Header title={t.kv.title} subtitle={t.kv.subtitle}><Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>{t.kv.create}</Button></Header>
			<div className={css.toolbar}>
				<SearchInput value={search} onChange={setSearch} />
				<span className={css.spacer} />
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<Loaded query={query}>{() => (
				<DataTable label={t.kv.title} columns={columns} rows={rows} rowKey={b => b.bucket} onActivate={b => openTab('bucket', conn, b.bucket)}
					empty={<Empty icon={KeyRound}><p>{search ? t.common.noMatch : t.kv.empty}</p></Empty>} />
			)}</Loaded>
		</Split>
	)
}
