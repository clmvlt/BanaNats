import { useQuery } from '@tanstack/react-query'
import { Broom, KeyRound, Plus, RefreshCw, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { kv as api } from '@/api'
import type { KvEntry } from '@/api/types'
import { t } from '@/i18n/fr'
import { formatDate, formatNumber } from '@/lib/format'
import { useSaved } from '@/lib/prefs'
import { useAction } from '@/lib/query'
import { Badge, Button, confirm, css, Empty, IconButton, Loaded, SearchInput, Split, SwitchField } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { KeyDetail } from './KeyDetail'
import { ValueForm } from './ValueForm'

type Panel = { kind: 'new' } | { kind: 'key', key: string } | null

export function KeysPanel({ conn, bucket, allowTtl }: { conn: string, bucket: string, allowTtl: boolean }) {
	const query = useQuery({ queryKey: [conn, 'kv', bucket, 'keys'], queryFn: () => api.keys(conn, bucket) })
	const [search, setSearch] = useState('')
	const [showDeleted, setShowDeleted] = useSaved('kv.showDeleted', false)
	const [panel, setPanel] = useState<Panel>(null)
	const refresh = [[conn, 'kv']]

	const remove = useAction((key: string) => api.removeKey(conn, bucket, key), { done: (_, key) => t.kv.keyRemoved(key), failed: t.kv.keyRemoveFailed, refresh })
	const purge = useAction((key: string) => api.purgeKey(conn, bucket, key), { done: (_, key) => t.kv.keyPurged(key), failed: t.kv.keyPurgeFailed, refresh })
	const clean = useAction(() => api.purgeDeleted(conn, bucket), { done: t.kv.purgeDeletedDone, failed: t.kv.purgeDeletedFailed, refresh, onSuccess: () => setPanel(null) })
	const askRemove = async (key: string) => { if (await confirm({ title: t.kv.removeKey, body: t.kv.removeKeyBody(key), action: t.kv.removeKey })) remove.mutate(key) }
	const askPurge = async (key: string) => { if (await confirm({ title: t.kv.purgeKey, body: t.kv.purgeKeyBody(key), action: t.kv.purgeKey })) purge.mutate(key) }
	const askClean = async () => { if (await confirm({ title: t.kv.purgeDeleted, body: t.kv.purgeDeletedBody, action: t.kv.purgeDeleted })) clean.mutate() }

	const rows = useMemo(() => {
		const wanted = search.trim().toLowerCase()
		return (query.data ?? []).filter(k => (showDeleted || !k.is_deleted) && k.key.toLowerCase().includes(wanted)).sort((a, b) => a.key.localeCompare(b.key, 'fr', { numeric: true }))
	}, [query.data, search, showDeleted])

	const columns: Column<KvEntry>[] = [
		{ id: 'key', label: t.kv.key, width: 'minmax(140px, 2fr)', sort: k => k.key, render: k => <span className={css.mono} title={k.key}>{k.key}</span> },
		{ id: 'state', label: t.common.state, width: '90px', sort: k => k.is_deleted ? 1 : 0, render: k => k.is_deleted && <Badge tone="warn">{t.kv.deleted}</Badge> },
		{ id: 'revision', label: t.kv.revision, width: '80px', right: true, sort: k => k.revision, render: k => formatNumber(k.revision) },
		{ id: 'date', label: t.kv.updatedAt, width: '150px', sort: k => k.last_update, render: k => formatDate(k.last_update) },
		{ id: 'actions', label: '', width: '32px', render: k => (
			<RowActions>{k.is_deleted
				? <IconButton danger icon={Broom} label={t.kv.purgeKey} onClick={() => void askPurge(k.key)} />
				: <IconButton danger icon={Trash2} label={t.kv.removeKey} onClick={() => void askRemove(k.key)} />}</RowActions>
		) },
	]
	const activeKey = panel?.kind === 'key' ? panel.key : null

	return (
		<Split id="keys" detail={panel && (panel.kind === 'new'
			? <ValueForm conn={conn} bucket={bucket} allowTtl={allowTtl} onDone={key => setPanel({ kind: 'key', key })} onClose={() => setPanel(null)} />
			: <KeyDetail key={panel.key} conn={conn} bucket={bucket} name={panel.key} onRemove={() => void askRemove(panel.key)} onPurge={() => void askPurge(panel.key)} onClose={() => setPanel(null)} />)}>
			<div className={css.toolbar}>
				<Button variant="primary" icon={Plus} onClick={() => setPanel({ kind: 'new' })}>{t.kv.newKey}</Button>
				<SearchInput value={search} onChange={setSearch} />
				<SwitchField label={t.kv.showDeleted} checked={showDeleted} onChange={setShowDeleted} />
				<span className={css.spacer} />
				{query.data?.some(k => k.is_deleted) && <Button icon={Broom} busy={clean.isPending} onClick={() => void askClean()}>{t.kv.purgeDeleted}</Button>}
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<Loaded query={query}>{() => (
				<DataTable label={t.kv.keys} columns={columns} rows={rows} rowKey={k => k.key} activeKey={activeKey} onActivate={k => setPanel({ kind: 'key', key: k.key })}
					onDelete={([key]) => { if (rows.some(k => k.key === key && !k.is_deleted)) void askRemove(key) }}
					empty={<Empty icon={KeyRound}><p>{search ? t.common.noMatch : t.kv.emptyKeys}</p></Empty>} />
			)}</Loaded>
		</Split>
	)
}
