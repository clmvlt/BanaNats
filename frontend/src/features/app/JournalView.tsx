import { Broom, ScrollText } from 'lucide-react'
import { useState } from 'react'
import { t } from '@/i18n/fr'
import { formatDate } from '@/lib/format'
import { clearLog, useLog, type LogEntry } from '@/lib/log'
import { Badge, Button, css, DetailPanel, Empty, Header, Split } from '@/ui'
import { DataTable, type Column } from '@/ui/DataTable'

const TONE = { info: undefined, success: 'ok', warning: 'warn', error: 'red' } as const
const columns: Column<LogEntry>[] = [
	{ id: 'at', label: t.common.date, width: '150px', sort: e => e.at, render: e => formatDate(e.at) },
	{ id: 'level', label: t.common.state, width: '90px', sort: e => e.level, render: e => <Badge tone={TONE[e.level]}>{t.journal.level[e.level]}</Badge> },
	{ id: 'title', label: t.journal.what, width: 'minmax(160px, 1fr)', sort: e => e.title, render: e => e.title },
	{ id: 'detail', label: t.journal.detail, width: 'minmax(160px, 1.5fr)', sort: e => e.detail ?? '', render: e => e.detail },
]

export function JournalView() {
	const entries = useLog(s => s.entries)
	const [active, setActive] = useState<LogEntry | null>(null)
	return (
		<Split id="journal" detail={active && <DetailPanel title={active.title} onClose={() => setActive(null)}><p>{formatDate(active.at)}</p>{active.detail && <p className={css.dialogBody}>{active.detail}</p>}</DetailPanel>}>
			<Header title={t.journal.title}><Button icon={Broom} disabled={!entries.length} onClick={() => { clearLog(); setActive(null) }}>{t.journal.clear}</Button></Header>
			<DataTable label={t.journal.title} columns={columns} rows={entries} rowKey={e => String(e.id)} activeKey={active && String(active.id)} onActivate={setActive} empty={<Empty icon={ScrollText}><p>{t.journal.empty}</p></Empty>} />
		</Split>
	)
}
