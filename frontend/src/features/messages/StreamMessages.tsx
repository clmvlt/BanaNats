import { keepPreviousData, useInfiniteQuery } from '@tanstack/react-query'
import { GitCompare, RefreshCw, Send, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import { streams as api } from '@/api'
import type { Message, StreamInfo } from '@/api/types'
import { useTabActive } from '@/app/active'
import { displayPayload } from '@/features/payload/format'
import { PayloadPreview } from '@/features/payload/PayloadPreview'
import { FormatSelect } from '@/features/payload/PayloadView'
import { PublishForm } from '@/features/publish/PublishForm'
import { t } from '@/i18n/fr'
import { dateKey, formatBytes, formatDate, formatNumber } from '@/lib/format'
import { useFormat, usePrefs, useSaved } from '@/lib/prefs'
import { queryClient } from '@/lib/query'
import { Button, css, DetailPanel, Empty, IconButton, Input, Loaded, Select, Split, Tip } from '@/ui'
import { CodeDiff } from '@/ui/CodeEditor'
import { DataTable, RowActions, type Column } from '@/ui/DataTable'
import { isBackward, nextCursor, pageRequest, parseFrom, sortPage, type From } from './filter'
import { MessageDetail } from './MessageDetail'
import { useArrivals } from './useArrivals'
import { deleteDenied, useDeleteMessages } from './useDeleteMessages'

type Panel = { kind: 'message', message: Message } | { kind: 'compare', pair: [Message, Message] } | { kind: 'publish' } | null
const keyOf = (m: Message) => String(m.seq_num)

export function StreamMessages({ conn, stream }: { conn: string, stream: StreamInfo }) {
	const name = stream.config.name
	const [subjectText, setSubjectText] = useState('')
	const [fromKind, setFromKind] = useSaved<From['kind']>('messages.from', 'last')
	// une séquence ou une date n'a de sens que pour son stream
	const [fromText, setFromText] = useSaved(`messages.from.${fromKind}:${conn}/${name}`, '')
	const [picked, setPicked] = useState(false)
	const [checked, setChecked] = useState<ReadonlySet<string>>(new Set())
	const [panel, setPanel] = useState<Panel>(null)
	const [format, setFormat] = useFormat()
	const pageSize = usePrefs(s => s.pageSize)
	const denied = deleteDenied(stream.config)

	// les filtres s'appliquent à la validation du champ, pas à chaque frappe
	const [filter, setFilter] = useState<{ subjects: string[], from: From }>(() => ({ subjects: [], from: parseFrom(fromKind, fromText) }))
	const apply = (kind = fromKind) => {
		setFilter({ subjects: subjectText.split(/[\s,]+/).filter(Boolean), from: parseFrom(kind, fromText) })
		setChecked(new Set())
	}

	const queryKey = [conn, 'streams', name, 'messages', filter, pageSize]
	const query = useInfiniteQuery({
		queryKey,
		queryFn: async ({ pageParam, signal }) => sortPage(await api.messages(conn, name, pageRequest(filter.from, filter.subjects, pageSize, pageParam), signal), filter.from),
		initialPageParam: null as number | null,
		getNextPageParam: page => nextCursor(page, filter.from, pageSize),
		placeholderData: keepPreviousData,
	})
	const visible = useTabActive()
	// lue dans l'ordre d'arrivée, la liste ne se complète qu'une fois la fin atteinte
	useArrivals({ conn, stream: name, queryKey, filter, pageSize, enabled: visible && query.isSuccess && !query.isPlaceholderData && (isBackward(filter.from) || !query.hasNextPage) })
	const rows = useMemo(() => query.data?.pages.flat() ?? [], [query.data])

	const remove = useDeleteMessages(conn, name, deleted => {
		const gone = new Set(deleted.map(String))
		setChecked(old => new Set([...old].filter(k => !gone.has(k))))
		setPanel(p => (p?.kind === 'message' && gone.has(keyOf(p.message))) || (p?.kind === 'compare' && p.pair.some(m => gone.has(keyOf(m)))) ? null : p)
	})
	const pair = rows.filter(m => checked.has(keyOf(m)))
	const active = panel?.kind === 'message' ? panel.message : undefined

	const columns: Column<Message>[] = [
		{ id: 'seq', label: t.messages.seq, width: '80px', right: true, sort: m => m.seq_num, render: m => m.seq_num },
		{ id: 'subject', label: t.messages.subject, width: 'minmax(110px, 1fr)', sort: m => m.subject, render: m => <span className={css.mono} title={m.subject}>{m.subject}</span> },
		{ id: 'payload', label: t.common.value, width: 'minmax(120px, 2.4fr)', render: m => <PayloadPreview payload={m.payload} subject={m.subject} format={format} /> },
		{ id: 'size', label: t.common.size, width: '70px', right: true, sort: m => m.payload.length, render: m => formatBytes(m.payload.length) },
		{ id: 'date', label: t.messages.received, width: '146px', sort: m => dateKey(m.received_at), render: m => formatDate(m.received_at) },
		{ id: 'actions', label: '', width: '32px', render: m => <RowActions><IconButton danger icon={Trash2} label={t.messages.remove} reason={denied} onClick={() => void remove.ask([m.seq_num])} /></RowActions> },
	]

	const refresh = () => void queryClient.invalidateQueries({ queryKey: [conn, 'streams'] })
	const detail = panel?.kind === 'message' ? (
		<MessageDetail conn={conn} onSent={refresh} message={panel.message} title={t.messages.detail(panel.message.seq_num)} format={format} onFormat={setFormat}
			deleteReason={denied} onDelete={() => void remove.ask([panel.message.seq_num])} onClose={() => setPanel(null)} />
	) : panel?.kind === 'compare' ? (
		<DetailPanel title={t.messages.compareTitle(panel.pair[0].seq_num, panel.pair[1].seq_num)} onClose={() => setPanel(null)} actions={<FormatSelect value={format} onChange={setFormat} />}>
			<div className={css.editor}><CodeDiff before={displayPayload(panel.pair[0].payload, format).text} after={displayPayload(panel.pair[1].payload, format).text} language={displayPayload(panel.pair[1].payload, format).language} /></div>
		</DetailPanel>
	) : panel?.kind === 'publish' && (
		<DetailPanel bare title={t.publish.title} onClose={() => setPanel(null)}>
			<PublishForm conn={conn} subject={stream.config.subjects?.[0]?.replace(/[*>].*$/, '') ?? ''} onSent={refresh} />
		</DetailPanel>
	)

	return (
		<Split id="messages" detail={detail}>
			<form className={css.toolbar} onSubmit={e => { e.preventDefault(); apply() }}>
				<Input style={{ flex: '1 1 170px', width: 'auto' }} aria-label={t.messages.filterSubjects} placeholder={t.messages.filterSubjects} value={subjectText}
					onChange={e => setSubjectText(e.target.value)} onBlur={() => apply()} />
				<Select style={{ width: 210 }} aria-label={t.messages.from} value={fromKind} options={[['last', t.messages.fromLast], ['seq', t.messages.fromSeq], ['date', t.messages.fromDate]]}
					onChange={kind => { setFromKind(kind); setPicked(true); if (kind === 'last') apply(kind) }} />
				{fromKind !== 'last' && <Input key={fromKind} style={{ width: 190 }} autoFocus={picked} aria-label={t.messages.from} type={fromKind === 'date' ? 'datetime-local' : 'number'} step={1} min={fromKind === 'seq' ? 1 : undefined}
					value={fromText} onChange={e => setFromText(e.target.value)} onBlur={() => apply()} />}
				<FormatSelect value={format} onChange={setFormat} />
				<IconButton type="button" icon={RefreshCw} label={t.common.refresh} onClick={refresh} />
				{/* Entrée valide les filtres même avec deux champs */}
				<button type="submit" hidden />
			</form>
			<div className={css.toolbar}>
				<Tip text={denied ?? t.messages.removeMany(Math.max(checked.size, 1))}>
					<span><Button variant="danger" icon={Trash2} busy={remove.busy} disabled={!!denied || checked.size === 0} onClick={() => void remove.ask([...checked].map(Number))}>{t.messages.removeButton(checked.size)}</Button></span>
				</Tip>
				<Tip text={t.messages.compareHelp}>
					<span><Button icon={GitCompare} disabled={checked.size !== 2 || pair.length !== 2} onClick={() => setPanel({ kind: 'compare', pair: [...pair].sort((a, b) => a.seq_num - b.seq_num) as [Message, Message] })}>{t.messages.compare}</Button></span>
				</Tip>
				{checked.size > 0 && <span className={css.soft}>{t.messages.selected(checked.size)}</span>}
				<span className={css.spacer} />
				<Button icon={Send} onClick={() => setPanel({ kind: 'publish' })}>{t.publish.title}</Button>
			</div>
			<Loaded query={query}>{() => (
				<DataTable steady label={t.streams.messages} columns={columns} rows={rows} rowKey={keyOf} activeKey={active && keyOf(active)} onActivate={message => setPanel({ kind: 'message', message })}
					checked={checked} onChecked={setChecked} onDelete={denied ? undefined : keys => void remove.ask(keys.map(Number))}
					onEnd={() => { if (query.hasNextPage && !query.isFetching) void query.fetchNextPage() }}
					footer={<p className={css.listEnd}>{query.hasNextPage ? t.messages.loadingMore : t.messages.end(formatNumber(rows.length))}</p>}
					empty={<Empty><p>{t.messages.empty}</p></Empty>} />
			)}</Loaded>
		</Split>
	)
}
