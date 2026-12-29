import { useQuery } from '@tanstack/react-query'
import { FileInput, Plus, Server, SlidersHorizontal, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { connections as api } from '@/api'
import type { Connection } from '@/api/types'
import { expand, openTab } from '@/app/tabs'
import { Logo } from '@/brand/Logo'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { Button, css, Dialog, Empty, Field, Header, IconButton, Input, Loaded, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { envProps } from '@/ui/env'
import { ConnectionForm } from './ConnectionForm'
import { useConnectionOrder } from './useConnectionOrder'
import { useDeleteConnection } from './useDeleteConnection'

const open = (id: string) => { expand(id); openTab('streams', id) }

export function ConnectionsView() {
	const query = useQuery({ queryKey: ['connections'], queryFn: api.list })
	const { ordered } = useConnectionOrder(query.data ?? [])
	const [creating, setCreating] = useState(false)
	const [importing, setImporting] = useState(false)
	const remove = useDeleteConnection()
	const columns: Column<Connection>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(140px, 1fr)', sort: c => c.name, render: c => <strong>{c.color && <span className={css.envDot} {...envProps(c.color)} />}{c.name}</strong> },
		{ id: 'hosts', label: t.connections.hosts, width: 'minmax(160px, 2fr)', sort: c => c.hosts?.join(', ') ?? '', render: c => <span className={css.mono}>{c.hosts?.join(', ')}</span> },
		{ id: 'actions', label: '', width: '66px', render: c => (
			<RowActions>
				<IconButton icon={SlidersHorizontal} label={t.connections.settings} onClick={() => openTab('connection', c.id)} />
				<IconButton danger icon={Trash2} label={t.connections.remove} onClick={() => void remove(c)} />
			</RowActions>
		) },
	]
	const add = <Button variant="primary" icon={Plus} onClick={() => setCreating(true)}>{t.connections.create}</Button>
	const importCli = <Button icon={FileInput} onClick={() => setImporting(true)}>{t.connections.importCli}</Button>

	return (
		<Split id="home" detail={creating && <ConnectionForm onClose={() => setCreating(false)} onSaved={c => { setCreating(false); open(c.id) }} />}>
			<Loaded query={query}>{list => list.length === 0
				? <Empty title={t.app.tagline}><Logo large /><p>{t.connections.empty}</p><p>{t.connections.localHint}</p><div className={css.actions}>{add}{importCli}</div></Empty>
				: <>
					<Header title={t.connections.title}>{importCli}{add}</Header>
					<DataTable label={t.connections.title} columns={columns} rows={ordered} rowKey={c => c.id} onActivate={c => open(c.id)} empty={<Empty icon={Server} />} />
				</>}</Loaded>
			{importing && <ImportDialog onClose={() => setImporting(false)} />}
		</Split>
	)
}

function ImportDialog({ onClose }: { onClose: () => void }) {
	const [dir, setDir] = useState('')
	const [errors, setErrors] = useState<string[]>([])
	const run = useAction((path: string) => api.importCli(path), {
		done: r => t.connections.imported(r.connections?.length ?? 0), failed: t.connections.importFailed, refresh: [['connections']],
		onSuccess: r => {
			const failed = (r.imports ?? []).filter(i => i.error).map(i => i.name || i.path)
			setErrors(failed)
			if (!failed.length) onClose()
		},
	})
	return (
		<Dialog title={t.connections.importTitle} open onClose={onClose}>
			<form className={css.section} onSubmit={e => { e.preventDefault(); run.mutate(dir.trim()) }}>
				<Field label={t.connections.importPath} help={t.connections.importHelp}><Input autoFocus value={dir} onChange={e => setDir(e.target.value)} /></Field>
				{errors.length > 0 && <p className={css.note}>{t.connections.importErrors} {errors.join(', ')}</p>}
				<div className={css.actions}>
					<Button onClick={onClose}>{errors.length ? t.common.close : t.common.cancel}</Button>
					<Button type="submit" variant="primary" busy={run.isPending} disabled={!dir.trim()}>{t.connections.import}</Button>
				</div>
			</form>
		</Dialog>
	)
}
