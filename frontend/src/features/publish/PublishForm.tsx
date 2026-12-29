import { Send } from 'lucide-react'
import { useState } from 'react'
import { connections as api } from '@/api'
import type { Message } from '@/api/types'
import { ConnectionTag } from '@/features/connections/ConnectionTag'
import { HeadersField } from '@/features/headers/HeadersField'
import { EditFormatSelect, isEditable, PayloadEditor } from '@/features/payload/PayloadEditor'
import { editableText } from '@/features/payload/format'
import { t } from '@/i18n/fr'
import { activeRules, autoRows } from '@/lib/autoHeaders'
import { copiedHeaders, fromRows, headerError, toRows } from '@/lib/headers'
import { usePrefs, useSaved } from '@/lib/prefs'
import { useAction } from '@/lib/query'
import { Button, css, Field, Input } from '@/ui'
import { MSG_FORMAT, toPayload } from '@/utils/editor'

interface Props {
	conn: string
	subject?: string
	/** Message dont le formulaire part. */
	from?: Message
	fromFormat?: MSG_FORMAT
	onSent?: () => void
}

/** Envoie un message. Occupe un panneau : corps défilant, boutons toujours visibles. */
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
	const ready = !!subject.trim() && !headers.some(headerError)

	return (
		<>
			<div className={css.panelBody}>
				<Field label={t.publish.subject}><Input value={subject} placeholder="orders.new" onChange={e => setSubject(e.target.value)} /></Field>
				<HeadersField rows={headers} onChange={setHeaders} />
				{auto.length > 0 && <p className={css.help}>{t.headers.autoAdded(auto.map(rule => `${rule.name.trim()} (${t.headers.kinds[rule.kind]})`).join(', '))}</p>}
				<div className={css.section} style={{ gap: 8, flex: '1 0 auto' }}>
					<div className={css.inline}><strong>{t.publish.payload}</strong><span className={css.spacer} /><EditFormatSelect value={format} onChange={changeFormat} /></div>
					{text === null ? <p className={css.note}>{t.publish.binary}</p>
						: (
							<div className={css.fillBox}>
								<PayloadEditor text={text} format={format} subject={subject} onChange={next => { setText(next); setTouched(true) }} />
							</div>
						)}
				</div>
			</div>
			<div className={css.panelFoot}>
				<ConnectionTag conn={conn} />
				<Button variant="primary" icon={Send} busy={publish.isPending} disabled={!ready} onClick={() => publish.mutate()}>{t.publish.send}</Button>
			</div>
		</>
	)
}
