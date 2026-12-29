import { useQuery } from '@tanstack/react-query'
import { Package, Plus, RefreshCw, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { objects as api } from '@/api'
import type { ObjectStore } from '@/api/types'
import { openTab } from '@/app/tabs'
import { ConfigForm } from '@/features/config/ConfigForm'
import { newStore, storeSections } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { formatBytes, formatDuration } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Button, css, Empty, Header, IconButton, Loaded, SearchInput, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { useDeleteStore } from './useDeleteStore'

export function StoresView({ conn }: { conn: string }) {
	const query = useQuery({ queryKey: [conn, 'objects'], queryFn: () => api.list(conn) })
	const [search, setSearch] = useState('')
	const [creating, setCreating] = useState(false)
	const remove = useDeleteStore(conn)
	const create = useAction(api.create.bind(null, conn), {
		done: b => t.kv.created(b.bucket), failed: t.kv.createFailed, refresh: [[conn, 'objects'], [conn, 'streams']],
		onSuccess: b => { setCreating(false); openTab('store', conn, b.bucket) },
	})
	const rows = useMemo(() => (query.data ?? []).filter(b => b.bucket.toLowerCase().includes(search.trim().toLowerCase())), [query.data, search])
	const columns: Column<ObjectStore>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(140px, 1fr)', sort: b => b.bucket, render: b => <strong>{b.bucket}</strong> },
		{ id: 'description', label: t.fields.description, width: 'minmax(120px, 2fr)', sort: b => b.description ?? '', render: b => b.description },
		{ id: 'ttl', label: t.kv.ttl, width: '110px', right: true, sort: b => b.ttl, render: b => formatDuration(b.ttl) },
		{ id: 'size', label: t.common.size, width: '100px', right: true, sort: b => b.size, render: b => formatBytes(b.size) },
		{ id: 'actions', label: '', width: '32px', render: b => <RowActions><IconButton danger icon={Trash2} label={t.kv.remove} onClick={() => void remove(b.bucket)} /></RowActions> },
	]
	return (
		<Split id="stores" detail={creating && (
			<ConfigForm title={t.kv.create} sections={storeSections} initial={newStore} editing={false} required="bucket" busy={create.isPending} onSave={c => create.mutate(c)} onClose={() => setCreating(false)} />
		)}>
			<Header title={t.objects.title}><Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>{t.kv.create}</Button></Header>
			<div className={css.toolbar}>
				<SearchInput value={search} onChange={setSearch} />
				<span className={css.spacer} />
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<Loaded query={query}>{() => (
				<DataTable label={t.objects.title} columns={columns} rows={rows} rowKey={b => b.bucket} onActivate={b => openTab('store', conn, b.bucket)}
					empty={<Empty icon={Package}><p>{search ? t.common.noMatch : t.objects.empty}</p></Empty>} />
			)}</Loaded>
		</Split>
	)
}
