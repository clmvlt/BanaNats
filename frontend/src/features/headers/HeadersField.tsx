import { Plus, X } from 'lucide-react'
import { useState, type ClipboardEvent } from 'react'
import { t } from '@/i18n/fr'
import { headerError, pastedRows, type HeaderRow } from '@/lib/headers'
import { Button, css, IconButton, Input } from '@/ui'

const h = t.headers

/** En-têtes modifiables : une ligne par valeur, le nom et la valeur dans deux champs. */
export function HeadersField({ rows, onChange }: { rows: HeaderRow[], onChange: (rows: HeaderRow[]) => void }) {
	// seule une ligne ajoutée à la main prend le focus, pas celles présentes à l'ouverture
	const [added, setAdded] = useState<number>()
	const set = (index: number, change: Partial<HeaderRow>) => onChange(rows.map((row, i) => i === index ? { ...row, ...change } : row))
	const add = () => { setAdded(rows.length); onChange([...rows, { name: '', value: '' }]) }
	const remove = (index: number) => { setAdded(undefined); onChange(rows.filter((_, i) => i !== index)) }
	const paste = (e: ClipboardEvent, index: number) => {
		const pasted = pastedRows(e.clipboardData.getData('text'))
		if (!pasted || rows[index].name) return
		e.preventDefault()
		onChange([...rows.slice(0, index), ...pasted, ...rows.slice(index + 1)])
	}

	return (
		<div className={css.field} role="group" aria-label={t.publish.headers}>
			<div className={css.inline}><strong>{t.publish.headers}</strong><span className={css.spacer} /><Button icon={Plus} onClick={add}>{h.add}</Button></div>
			{rows.map((row, i) => {
				const error = headerError(row)
				return (
					<div key={i}>
						<div className={css.headerRow}>
							<Input className={css.mono} value={row.name} placeholder={h.name} aria-label={`${h.name} ${i + 1}`} aria-invalid={!!error} autoFocus={i === added}
								onPaste={e => paste(e, i)} onChange={e => set(i, { name: e.target.value })} />
							<Input className={css.mono} value={row.value} placeholder={h.value} aria-label={`${h.value} ${i + 1}`}
								onChange={e => set(i, { value: e.target.value })} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); add() } }} />
							<IconButton icon={X} label={h.remove(row.name)} onClick={() => remove(i)} />
						</div>
						{error && <span role="alert" className={css.error}>{error}</span>}
					</div>
				)
			})}
		</div>
	)
}
