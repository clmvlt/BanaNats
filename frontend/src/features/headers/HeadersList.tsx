import { ChevronDown, ChevronRight, Pin, Waypoints } from 'lucide-react'
import { t } from '@/i18n/fr'
import { toRows, type HeaderRow } from '@/lib/headers'
import { useSaved } from '@/lib/prefs'
import { CopyButton, css, IconButton } from '@/ui'

/**
 * En-têtes en lecture : une ligne par valeur, chacune copiable et, avec `onFollow`, suivie dans les autres streams.
 * La liste se replie ; les en-têtes épinglés restent alors visibles. Ces choix valent pour tous les messages.
 */
export function HeadersList({ headers, onFollow }: { headers: Record<string, string[]> | null | undefined, onFollow?: (row: HeaderRow) => void }) {
	const [open, setOpen] = useSaved('headersOpen', true)
	const [pinned, setPinned] = useSaved<string[]>('headersPinned', [])
	const all = toRows(headers)
	if (!all.length) return null
	const isPinned = (name: string) => pinned.includes(name.toLowerCase())
	const togglePin = (name: string) => setPinned(isPinned(name) ? pinned.filter(p => p !== name.toLowerCase()) : [...pinned, name.toLowerCase()])
	const rows = open ? all : all.filter(row => isPinned(row.name))
	const Chevron = open ? ChevronDown : ChevronRight
	return (
		<section className={css.section} style={{ gap: 4 }}>
			<h3>
				<button type="button" className={css.foldButton} aria-expanded={open} title={open ? t.headers.hide : t.headers.show} onClick={() => setOpen(!open)}>
					<Chevron size={16} />{t.publish.headers} ({all.length})
				</button>
			</h3>
			{rows.length > 0 && <dl className={css.headerList}>
				{rows.map((row, i) => (
					<div key={i}><dt>{row.name}</dt><dd>{row.value}</dd><span className={css.cellActions}>
						<IconButton icon={Pin} label={t.headers.pin(row.name)} active={isPinned(row.name)} onClick={() => togglePin(row.name)} />
						{onFollow && <IconButton icon={Waypoints} label={t.follow.action(row.name)} onClick={() => onFollow(row)} />}
						<CopyButton value={row.value} label={t.headers.copy(row.name)} />
					</span></div>
				))}
			</dl>}
		</section>
	)
}
