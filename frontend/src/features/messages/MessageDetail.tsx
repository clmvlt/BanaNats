import { Pencil, Send, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { connections as api } from '@/api'
import type { Message } from '@/api/types'
import { openTab } from '@/app/tabs'
import { ConnectionTag } from '@/features/connections/ConnectionTag'
import { followName } from '@/features/follow/follow'
import { HeadersList } from '@/features/headers/HeadersList'
import { FormatSelect, PayloadView } from '@/features/payload/PayloadView'
import { PublishForm } from '@/features/publish/PublishForm'
import { t } from '@/i18n/fr'
import { formatBytes, formatDate } from '@/lib/format'
import { copiedHeaders, ownHeaders } from '@/lib/headers'
import { useAction } from '@/lib/query'
import { Button, CopyButton, css, DetailPanel, Tip } from '@/ui'
import { toEditorText, type MSG_FORMAT } from '@/utils/editor'

interface Props {
	conn: string
	message: Message
	title: string
	format: MSG_FORMAT
	onFormat: (f: MSG_FORMAT) => void
	onClose: () => void
	onDelete?: () => void
	/** Pourquoi la suppression est impossible. */
	deleteReason?: string
	/** Appelé après l'envoi d'une copie. */
	onSent?: () => void
}

export function MessageDetail({ conn, message, title, format, onFormat, onClose, onDelete, deleteReason, onSent }: Props) {
	// choisir un autre message referme le formulaire
	const [editing, setEditing] = useState<Message | null>(null)
	const resend = useAction(async () => api.publish(conn, { subject: message.subject, payload: message.payload, headers: copiedHeaders(message.headers) }), {
		done: () => t.messages.resent(message.subject), failed: t.publish.sendFailed, onSuccess: onSent,
	})
	if (editing === message) return (
		<DetailPanel bare title={t.messages.editResend} onClose={() => setEditing(null)}>
			<PublishForm conn={conn} from={message} fromFormat={format} onSent={onSent} />
		</DetailPanel>
	)
	return (
		<DetailPanel title={title} onClose={onClose}
			actions={<><FormatSelect value={format} onChange={onFormat} /><CopyButton value={() => toEditorText(message.payload, format)} /></>}
			footer={<>
				<ConnectionTag conn={conn} />
				<Button icon={Pencil} onClick={() => setEditing(message)}>{t.messages.editResend}</Button>
				<Tip text={t.messages.resendHelp}><Button icon={Send} busy={resend.isPending} onClick={() => resend.mutate()}>{t.messages.resend}</Button></Tip>
				{onDelete && (deleteReason
					? <Tip text={deleteReason}><span tabIndex={0}><Button variant="danger" icon={Trash2} disabled>{t.messages.removeButton(1)}</Button></span></Tip>
					: <Button variant="danger" icon={Trash2} onClick={onDelete}>{t.messages.removeButton(1)}</Button>)}
			</>}>
			<dl className={css.props}>
				<dt>{t.messages.subject}</dt><dd className={css.mono}>{message.subject}</dd>
				<dt>{t.messages.received}</dt><dd>{formatDate(message.received_at)}</dd>
				<dt>{t.common.size}</dt><dd>{formatBytes(message.payload.length)}</dd>
			</dl>
			<HeadersList headers={ownHeaders(message.headers)} onFollow={row => openTab('follow', conn, followName(row))} />
			<PayloadView payload={message.payload} subject={message.subject} format={format} />
		</DetailPanel>
	)
}
