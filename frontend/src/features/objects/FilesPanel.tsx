import { useQuery } from '@tanstack/react-query'
import { Download, FileBox, RefreshCw, Trash2, Upload } from 'lucide-react'
import { useMemo, useRef, useState } from 'react'
import { objects as api } from '@/api'
import type { ObjectInfo } from '@/api/types'
import { t } from '@/i18n/fr'
import { saveBlob } from '@/lib/download'
import { formatBytes, formatDate } from '@/lib/format'
import { useAction } from '@/lib/query'
import { Button, confirm, css, Empty, IconButton, Loaded, SearchInput, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { FileDetail } from './FileDetail'

export function FilesPanel({ conn, bucket }: { conn: string, bucket: string }) {
	const query = useQuery({ queryKey: [conn, 'objects', bucket, 'files'], queryFn: () => api.files(conn, bucket) })
	const [search, setSearch] = useState('')
	const [active, setActive] = useState<string | null>(null)
	const [dropping, setDropping] = useState(false)
	const picker = useRef<HTMLInputElement>(null)
	const refresh = [[conn, 'objects']]

	const upload = useAction(async (files: File[]) => {
		for (const file of files) await api.upload(conn, bucket, file)
	}, { done: (_, files) => t.objects.uploaded(files.map(f => f.name).join(', ')), failed: t.objects.uploadFailed, refresh })
	const send = async (list: FileList | null) => {
		const files = [...list ?? []]
		if (!files.length) return
		const existing = files.filter(f => query.data?.some(o => o.name === f.name)).map(f => f.name)
		if (existing.length && !await confirm({ title: t.objects.replace, body: t.objects.replaceBody(existing.join('\n')), action: t.objects.replace })) return
		upload.mutate(files)
	}
	const download = useAction(async (name: string) => saveBlob(await api.download(conn, bucket, name), name), { failed: t.objects.downloadFailed })
	const remove = useAction((name: string) => api.removeFile(conn, bucket, name), {
		done: (_, name) => t.objects.fileRemoved(name), failed: t.objects.fileRemoveFailed, refresh, onSuccess: (_, name) => setActive(a => a === name ? null : a),
	})
	const askRemove = async (name: string) => { if (await confirm({ title: t.objects.removeFile, body: t.objects.removeFileBody(name), action: t.objects.removeFile })) remove.mutate(name) }

	const rows = useMemo(() => (query.data ?? []).filter(o => o.name.toLowerCase().includes(search.trim().toLowerCase())), [query.data, search])
	const current = query.data?.find(o => o.name === active)
	const columns: Column<ObjectInfo>[] = [
		{ id: 'name', label: t.fields.name, width: 'minmax(140px, 2fr)', sort: o => o.name, render: o => <span title={o.name}>{o.name}</span> },
		{ id: 'size', label: t.common.size, width: '90px', right: true, sort: o => o.size, render: o => formatBytes(o.size) },
		{ id: 'date', label: t.objects.modified, width: '150px', sort: o => o.mtime, render: o => formatDate(o.mtime) },
		{ id: 'actions', label: '', width: '66px', render: o => (
			<RowActions>
				<IconButton icon={Download} label={t.objects.download} onClick={() => download.mutate(o.name)} />
				<IconButton danger icon={Trash2} label={t.objects.removeFile} onClick={() => void askRemove(o.name)} />
			</RowActions>
		) },
	]

	return (
		<Split id="files" detail={current && (
			<FileDetail key={current.nuid + current.mtime} conn={conn} bucket={bucket} file={current} onRenamed={setActive} onClose={() => setActive(null)}
				onDownload={() => download.mutate(current.name)} onRemove={() => void askRemove(current.name)} />
		)}>
			<div className={css.toolbar}>
				<Button variant="primary" icon={Upload} busy={upload.isPending} onClick={() => picker.current?.click()}>{t.objects.upload}</Button>
				<input ref={picker} type="file" multiple hidden aria-label={t.objects.upload} onChange={e => { void send(e.target.files); e.target.value = '' }} />
				<SearchInput value={search} onChange={setSearch} />
				<span className={css.spacer} />
				<IconButton icon={RefreshCw} label={t.common.refresh} onClick={() => void query.refetch()} />
			</div>
			<div className={css.dropZone} data-dropping={dropping || undefined} data-label={t.objects.drop}
				onDragOver={e => { if (e.dataTransfer.types.includes('Files')) { e.preventDefault(); setDropping(true) } }}
				onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDropping(false) }}
				onDrop={e => { e.preventDefault(); setDropping(false); void send(e.dataTransfer.files) }}>
				<Loaded query={query}>{() => (
					<DataTable label={t.objects.files} columns={columns} rows={rows} rowKey={o => o.name} activeKey={active} onActivate={o => setActive(o.name)} onDelete={([name]) => void askRemove(name)}
						empty={<Empty icon={FileBox}><p>{search ? t.common.noMatch : t.objects.emptyFiles}</p></Empty>} />
				)}</Loaded>
			</div>
		</Split>
	)
}
