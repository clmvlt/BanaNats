import { Reply, Send } from 'lucide-react'
import { useState } from 'react'
import { connections as api } from '@/api'
import type { Message } from '@/api/types'
import { HeadersField } from '@/features/headers/HeadersField'
import { HeadersList } from '@/features/headers/HeadersList'
import { EditFormatSelect, isEditable, PayloadEditor } from '@/features/payload/PayloadEditor'
import { editableText } from '@/features/payload/format'
import { PayloadView } from '@/features/payload/PayloadView'
import { t } from '@/i18n/fr'
import { activeRules, autoRows } from '@/lib/autoHeaders'
import { copiedHeaders, fromRows, headerError, toRows } from '@/lib/headers'
import { usePrefs, useSaved } from '@/lib/prefs'
import { useAction } from '@/lib/query'
import { Button, css, Field, Input } from '@/ui'
import { MSG_FORMAT, toPayload } from '@/utils/editor'

/** Attente d'une réponse, en millisecondes. */
const REPLY_TIMEOUT = 5000

interface Props {
	conn: string
	subject?: string
	/** Message dont le formulaire part. */
	from?: Message
	fromFormat?: MSG_FORMAT
	onSent?: () => void
}

/** Envoie un message, ou en fait une requête et montre la réponse. */
export function PublishForm({ conn, subject: initial = '', from, fromFormat, onSent }: Props) {
	const [subject, setSubject] = useState(from?.subject ?? initial)
	const rules = usePrefs(s => s.autoHeaders)
	const [headers, setHeaders] = useState(() => {
		// une copie modifiée est un nouveau message : ses en-têtes automatiques sont régénérés
		const replaced = from ? activeRules(rules, from.subject).map(rule => rule.name.trim().toLowerCase()) : []
		return toRows(copiedHeaders(from?.headers)).filter(row => !replaced.includes(row.name.toLowerCase()))
	})
	const auto = activeRules(rules, subject, headers)
	const [savedFormat, setSavedFormat] = useSaved('editFormat', MSG_FORMAT.JSON)
	const [format, setFormat] = useState(fromFormat && isEditable(fromFormat) ? fromFormat : from ? MSG_FORMAT.JSON : savedFormat)
	const original = from?.payload ?? ''
	const [text, setText] = useState(() => editableText(original, format))
	const [touched, setTouched] = useState(false)
	const [reply, setReply] = useState<Message | null>(null)

	const changeFormat = (next: MSG_FORMAT) => {
		// passer d'un format texte à un autre garde la saisie ; le CBOR se relit depuis le message de départ
		if (from && (text === null || !touched)) setText(editableText(original, next))
		setFormat(next)
		setSavedFormat(next)
	}
	const message = () => {
		// sans modification, les octets d'origine repartent tels quels
		const { payload, error } = from && (text === null || !touched) ? { payload: original } : toPayload(text ?? '', format)
		if (payload === undefined) throw new Error(error)
		return { subject: subject.trim(), payload, headers: fromRows([...headers, ...autoRows(auto)]) }
	}
	const publish = useAction(async () => api.publish(conn, message()), { done: () => t.publish.sent(subject.trim()), failed: t.publish.sendFailed, onSuccess: onSent })
	const request = useAction(async () => api.request(conn, message(), REPLY_TIMEOUT), { failed: t.publish.requestFailed, onSuccess: r => { setReply(r); onSent?.() } })
	const ready = !!subject.trim() && !headers.some(headerError)

	return (
		<>
			<Field label={t.publish.subject}><Input value={subject} placeholder="orders.new" onChange={e => setSubject(e.target.value)} /></Field>
			<div className={css.section} style={{ flex: '1 0 230px' }}>
				<div className={css.inline}><strong>{t.publish.payload}</strong><span className={css.spacer} /><EditFormatSelect value={format} onChange={changeFormat} /></div>
				{text === null ? <p className={css.note}>{t.publish.binary}</p>
					: <PayloadEditor text={text} format={format} subject={subject} onChange={next => { setText(next); setTouched(true) }} />}
			</div>
			<HeadersField rows={headers} onChange={setHeaders} />
			{auto.length > 0 && <p className={css.help}>{t.headers.autoAdded(auto.map(rule => `${rule.name.trim()} (${t.headers.kinds[rule.kind]})`).join(', '))}</p>}
			<div className={css.inline}>
				<Button variant="primary" icon={Send} busy={publish.isPending} disabled={!ready} onClick={() => publish.mutate()}>{t.publish.title}</Button>
				<Button icon={Reply} busy={request.isPending} disabled={!ready} onClick={() => { setReply(null); request.mutate() }}>{t.publish.request}</Button>
			</div>
			{reply && <div className={css.section} style={{ flex: '1 0 200px' }}><h3>{t.publish.reply}</h3><HeadersList headers={reply.headers} /><PayloadView payload={reply.payload} subject={reply.subject} format={MSG_FORMAT.JSON} /></div>}
		</>
	)
}
