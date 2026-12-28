import { Download, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { objects as api } from '@/api'
import type { ObjectInfo } from '@/api/types'
import { parseMap, showMap } from '@/features/config/ConfigForm'
import { HeadersField } from '@/features/headers/HeadersField'
import { t } from '@/i18n/fr'
import { formatBytes, formatDate } from '@/lib/format'
import { filledRows, fromRows, headerError, toRows } from '@/lib/headers'
import { useAction } from '@/lib/query'
import { Button, css, DetailPanel, Field, Input, Textarea } from '@/ui'

interface Props { conn: string, bucket: string, file: ObjectInfo, onRenamed: (name: string) => void, onDownload: () => void, onRemove: () => void, onClose: () => void }

export function FileDetail({ conn, bucket, file, onRenamed, onDownload, onRemove, onClose }: Props) {
	const initial = { name: file.name, description: file.description ?? '', metadata: showMap(file.metadata), headers: toRows(file.headers) }
	const [draft, setDraft] = useState(initial)
	const set = (change: Partial<typeof initial>) => setDraft(d => ({ ...d, ...change }))
	const save = useAction(async () => api.updateMeta(conn, bucket, file.name, {
		name: draft.name.trim(), description: draft.description, metadata: parseMap(draft.metadata), headers: fromRows(draft.headers),
	}), { done: o => t.objects.metaSaved(o.name), failed: t.objects.metaFailed, refresh: [[conn, 'objects']], onSuccess: o => onRenamed(o.name) })
	const dirty = JSON.stringify({ ...draft, headers: filledRows(draft.headers) }) !== JSON.stringify(initial)

	return (
		<DetailPanel title={file.name} onClose={onClose} footer={<>
			<Button variant="danger" icon={Trash2} onClick={onRemove}>{t.objects.removeFile}</Button>
			<Button icon={Download} onClick={onDownload}>{t.objects.download}</Button>
			<Button variant="primary" busy={save.isPending} disabled={!dirty || !draft.name.trim() || draft.headers.some(headerError)} onClick={() => save.mutate()}>{t.common.save}</Button>
		</>}>
			<dl className={css.props}>
				<dt>{t.common.size}</dt><dd>{formatBytes(file.size)}</dd>
				<dt>{t.objects.modified}</dt><dd>{formatDate(file.mtime)}</dd>
				<dt>{t.objects.chunks}</dt><dd>{file.chunks}</dd>
				<dt>{t.objects.digest}</dt><dd className={css.mono}>{file.digest ?? '–'}</dd>
			</dl>
			<Field label={t.fields.name}><Input value={draft.name} onChange={e => set({ name: e.target.value })} /></Field>
			<Field label={t.fields.description}><Input value={draft.description} onChange={e => set({ description: e.target.value })} /></Field>
			<Field label={t.fields.metadata} help={t.fields.metadataHelp}><Textarea rows={3} value={draft.metadata} onChange={e => set({ metadata: e.target.value })} /></Field>
			<HeadersField rows={draft.headers} onChange={headers => set({ headers })} />
		</DetailPanel>
	)
}
