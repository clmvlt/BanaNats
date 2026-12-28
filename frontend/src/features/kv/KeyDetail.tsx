import { useQuery } from '@tanstack/react-query'
import { Broom, Pencil, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { kv as api } from '@/api'
import type { KvEntry } from '@/api/types'
import { FormatSelect, PayloadView } from '@/features/payload/PayloadView'
import { t } from '@/i18n/fr'
import { formatBytes, formatDate } from '@/lib/format'
import { useFormat } from '@/lib/prefs'
import { Badge, Button, CopyButton, css, cx, DetailPanel, Loaded } from '@/ui'
import { toEditorText } from '@/utils/editor'
import { ValueForm } from './ValueForm'

interface Props { conn: string, bucket: string, name: string, onRemove: () => void, onPurge: () => void, onClose: () => void }

export function KeyDetail({ conn, bucket, name, onRemove, onPurge, onClose }: Props) {
	const query = useQuery({ queryKey: [conn, 'kv', bucket, 'keys', name], queryFn: () => api.entry(conn, bucket, name) })
	const [revision, setRevision] = useState<number | null>(null)
	const [editing, setEditing] = useState(false)
	const [format, setFormat] = useFormat()

	if (query.data === undefined) return <DetailPanel title={name} onClose={onClose}><Loaded query={query}>{() => null}</Loaded></DetailPanel>
	const entry = query.data
	const shown: KvEntry & { payload: string } = entry.history.find(h => h.revision === revision) ?? entry
	if (editing) return <ValueForm conn={conn} bucket={bucket} entry={shown} initialFormat={format} onDone={() => { setEditing(false); setRevision(null) }} onClose={() => setEditing(false)} />

	return (
		<DetailPanel title={name} onClose={onClose}
			actions={<><FormatSelect value={format} onChange={setFormat} /><CopyButton value={() => toEditorText(shown.payload, format)} /></>}
			footer={<>
				<Button variant="danger" icon={Broom} onClick={onPurge}>{t.streams.purge}</Button>
				{!entry.is_deleted && <Button variant="danger" icon={Trash2} onClick={onRemove}>{t.kv.removeKey}</Button>}
				<Button variant="primary" icon={Pencil} onClick={() => setEditing(true)}>{t.common.edit}</Button>
			</>}>
			<dl className={css.props}>
				<dt>{t.kv.revision}</dt><dd>{shown.revision}</dd>
				<dt>{t.kv.updatedAt}</dt><dd>{formatDate(shown.last_update)}</dd>
				<dt>{t.common.size}</dt><dd>{formatBytes(shown.payload.length)}</dd>
			</dl>
			{shown.is_deleted ? <p className={css.note}>{t.kv.deleted}</p> : <PayloadView payload={shown.payload} subject={name} format={format} />}
			{entry.history.length > 1 && (
				<section className={css.section}>
					<h3>{t.kv.history}</h3>
					<div className={css.versions}>
						{[...entry.history].reverse().map(h => (
							<button key={h.revision} type="button" aria-pressed={h.revision === shown.revision} className={cx(h.revision === shown.revision && css.on)} onClick={() => setRevision(h.revision)}>
								<span>{t.kv.viewing(h.revision)}</span><span className={css.soft}>{formatDate(h.last_update)}</span>
								{h.revision === entry.revision && <Badge tone="ok">{t.kv.current}</Badge>}
								{h.is_deleted && <Badge tone="warn">{t.kv.deleted}</Badge>}
							</button>
						))}
					</div>
				</section>
			)}
		</DetailPanel>
	)
}
