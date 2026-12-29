import { ExternalLink, RefreshCw } from 'lucide-react'
import { useState } from 'react'
import { useTabActive } from '@/app/active'
import { openTab } from '@/app/tabs'
import { MessageDetail } from '@/features/messages/MessageDetail'
import { PayloadPreview } from '@/features/payload/PayloadPreview'
import { FormatSelect } from '@/features/payload/PayloadView'
import { t } from '@/i18n/fr'
import { dateKey, formatDate, formatNumber } from '@/lib/format'
import { useFormat } from '@/lib/prefs'
import { css, Empty, Failure, Header, IconButton, Loading, Split } from '@/ui'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { keyOf, parseFollow, type Followed } from './follow'
import { useFollow } from './useFollow'

/** Tous les messages qui portent la même valeur d'en-tête, quel que soit leur stream. */
export function FollowView({ conn, name }: { conn: string, name: string }) {
	const header = parseFollow(name)
	const { rows, cursors, ready, full, error, progress, restart } = useFollow(conn, header, useTabActive())
	const [picked, setPicked] = useState<Followed | null>(null)
	const [format, setFormat] = useFormat()
	const active = picked && rows.find(m => keyOf(m) === keyOf(picked))

	const columns: Column<Followed>[] = [
		{ id: 'date', label: t.messages.received, width: '146px', sort: m => dateKey(m.received_at), render: m => formatDate(m.received_at) },
		{ id: 'stream', label: t.follow.stream, width: 'minmax(90px, .8fr)', sort: m => m.stream, render: m => <strong title={m.stream}>{m.stream}</strong> },
		{ id: 'subject', label: t.messages.subject, width: 'minmax(110px, 1fr)', sort: m => m.subject, render: m => <span className={css.mono} title={m.subject}>{m.subject}</span> },
		{ id: 'payload', label: t.common.value, width: 'minmax(120px, 2fr)', render: m => <PayloadPreview payload={m.payload} subject={m.subject} format={format} /> },
		{ id: 'seq', label: t.messages.seq, width: '80px', right: true, sort: m => m.seq_num, render: m => m.seq_num },
		{ id: 'actions', label: '', width: '32px', render: m => <RowActions><IconButton icon={ExternalLink} label={t.follow.openStream(m.stream)} onClick={() => openTab('stream', conn, m.stream)} /></RowActions> },
	]
	const status = full ? t.follow.full(formatNumber(rows.length))
		: !ready ? t.follow.searching(Math.floor(progress * 100))
		: t.follow.summary(rows.length, new Set(rows.map(m => m.stream)).size, cursors.size)

	return (
		<Split id="follow" detail={active && (
			<MessageDetail conn={conn} message={active} title={t.follow.detail(active.stream, active.seq_num)} format={format} onFormat={setFormat} onClose={() => setPicked(null)} />
		)}>
			<Header title={header.value || header.name} subtitle={header.value && header.name} />
			<div className={css.toolbar}>
				<span className={css.soft} role="status">{status}</span>
				<span className={css.spacer} />
				<FormatSelect value={format} onChange={setFormat} />
				<IconButton icon={RefreshCw} label={t.follow.restart} onClick={restart} />
			</div>
			{error !== undefined && !rows.length ? <Failure error={error} onRetry={restart} /> : !ready && !rows.length ? <Loading /> : (
				<DataTable label={t.follow.title} columns={columns} rows={rows} rowKey={keyOf} activeKey={active && keyOf(active)} onActivate={setPicked}
					empty={<Empty><p>{t.follow.empty}</p></Empty>} />
			)}
		</Split>
	)
}
