import { t } from '@/i18n/fr'
import { toRows } from '@/lib/headers'
import { CopyButton, css } from '@/ui'

/** En-têtes en lecture : une ligne par valeur, chacune copiable. */
export function HeadersList({ headers }: { headers: Record<string, string[]> | null | undefined }) {
	const rows = toRows(headers)
	if (!rows.length) return null
	return (
		<section className={css.section} style={{ gap: 4 }}>
			<h3>{t.publish.headers} ({rows.length})</h3>
			<dl className={css.headerList}>
				{rows.map((row, i) => (
					<div key={i}><dt>{row.name}</dt><dd>{row.value}</dd><CopyButton value={row.value} label={t.headers.copy(row.name)} /></div>
				))}
			</dl>
		</section>
	)
}
