import { useState } from 'react'
import { kv as api } from '@/api'
import type { KvEntry } from '@/api/types'
import { EditFormatSelect, isEditable, PayloadEditor } from '@/features/payload/PayloadEditor'
import { editableText } from '@/features/payload/format'
import { t } from '@/i18n/fr'
import { NS } from '@/lib/format'
import { useSaved } from '@/lib/prefs'
import { useAction } from '@/lib/query'
import { Button, css, DetailPanel, Field, Input } from '@/ui'
import { MSG_FORMAT, toPayload } from '@/utils/editor'

interface Props {
	conn: string
	bucket: string
	/** Valeur de départ ; absente pour une nouvelle clé. */
	entry?: { key: string, payload: string } & Partial<KvEntry>
	initialFormat?: MSG_FORMAT
	allowTtl?: boolean
	onDone: (key: string) => void
	onClose: () => void
}

export function ValueForm({ conn, bucket, entry, initialFormat, allowTtl, onDone, onClose }: Props) {
	const [key, setKey] = useState(entry?.key ?? '')
	const [ttl, setTtl] = useState('')
	const [savedFormat, setSavedFormat] = useSaved('editFormat', MSG_FORMAT.JSON)
	const [format, setFormat] = useState(initialFormat && isEditable(initialFormat) ? initialFormat : savedFormat)
	const [text, setText] = useState(() => editableText(entry?.payload ?? '', format))

	const save = useAction(async () => {
		const { payload, error } = toPayload(text ?? '', format)
		if (payload === undefined) throw new Error(error)
		return api.put(conn, bucket, key.trim(), payload, ttl ? Math.round(Number(ttl) * NS.s) : undefined)
	}, { done: () => t.kv.putDone(key.trim()), failed: t.kv.putFailed, refresh: [[conn, 'kv']], onSuccess: () => onDone(key.trim()) })

	const changeFormat = (next: MSG_FORMAT) => {
		// passer d'un format texte à un autre garde la saisie ; le CBOR se relit depuis la valeur
		if (text === null || next === MSG_FORMAT.CBOR || format === MSG_FORMAT.CBOR) setText(editableText(entry?.payload ?? '', next))
		setFormat(next)
		setSavedFormat(next)
	}
	const validKey = /^[-/_=.a-zA-Z0-9]+$/.test(key.trim()) && !/^\.|\.$/.test(key.trim())

	return (
		<DetailPanel title={entry ? entry.key : t.kv.newKey} onClose={onClose} actions={<EditFormatSelect value={format} onChange={changeFormat} />}
			footer={<>
				<Button onClick={onClose}>{t.common.cancel}</Button>
				<Button variant="primary" busy={save.isPending} disabled={!validKey || text === null} onClick={() => save.mutate()}>{t.common.save}</Button>
			</>}>
			{!entry && (
				<div className={css.grid2}>
					<Field label={t.kv.key} help={key && !validKey ? t.kv.invalidKey : t.kv.keyHelp}><Input autoFocus value={key} aria-invalid={!!key && !validKey} onChange={e => setKey(e.target.value)} /></Field>
					<Field label={t.kv.keyTtl} help={allowTtl ? t.kv.keyTtlHelp : t.kv.keyTtlDenied}><Input type="number" min={1} value={ttl} disabled={!allowTtl} onChange={e => setTtl(e.target.value)} /></Field>
				</div>
			)}
			{text === null ? <p className={css.note}>{t.kv.readOnlyFormat}</p> : <PayloadEditor text={text} format={format} subject={key} onChange={setText} />}
		</DetailPanel>
	)
}
