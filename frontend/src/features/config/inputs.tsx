import { Plus, X } from 'lucide-react'
import { useId, useState } from 'react'
import { t } from '@/i18n/fr'
import { Button, css, IconButton, Input } from '@/ui'
import { filterChars } from './chars'

interface FilteredProps {
	value: string
	forbidden: RegExp
	onChange: (value: string) => void
	onError: (error?: string) => void
	invalid: boolean
	label: string
	placeholder?: string
	disabled?: boolean
	autoFocus?: boolean
	describedBy?: string
	onEnter?: () => void
}

/** Champ où un caractère interdit n'est jamais écrit ; la raison est transmise à `onError`. */
function FilteredInput({ value, forbidden, onChange, onError, invalid, label, describedBy, onEnter, ...rest }: FilteredProps) {
	return (
		<Input {...rest} value={value} aria-label={label} aria-invalid={invalid} aria-describedby={describedBy} onBlur={() => onError()}
			onKeyDown={e => { if (e.key === 'Enter' && onEnter) { e.preventDefault(); onEnter() } }}
			onChange={e => {
				const input = e.target
				const { clean, error } = filterChars(input.value, forbidden)
				if (error) {
					// le curseur reste où il était au lieu de sauter à la fin
					const caret = filterChars(input.value.slice(0, input.selectionStart ?? undefined), forbidden).clean.length
					input.value = clean
					input.setSelectionRange(caret, caret)
				}
				onError(error)
				onChange(clean)
			}} />
	)
}

const Message = ({ id, error, help }: { id: string, error?: string, help?: string }) =>
	error ? <span id={id} role="alert" className={css.error}>{error}</span> : help ? <span id={id} className={css.help}>{help}</span> : null

interface FieldProps { label: string, help?: string, placeholder?: string, forbidden: RegExp, disabled: boolean }

export function NameField({ label, help, value, onChange, ...rest }: FieldProps & { value: string, onChange: (value: string) => void }) {
	const [error, setError] = useState<string>()
	const id = useId()
	return (
		<div className={css.field}>
			<span>{label}</span>
			<FilteredInput {...rest} label={label} value={value} onChange={onChange} onError={setError} invalid={!!error} describedBy={id} />
			<Message id={id} error={error} help={help} />
		</div>
	)
}

/** Liste de textes courts : une ligne par valeur, + pour en ajouter une. */
export function ListField({ label, help, addLabel, initial, onChange, disabled, ...rest }: FieldProps & { addLabel: string, initial: string[], onChange: (values: string[]) => void }) {
	const [rows, setRows] = useState(() => (initial.length ? initial : ['']).map((value, key) => ({ key, value })))
	const [added, setAdded] = useState<number>()
	const [error, setError] = useState<{ key: number, text: string }>()
	const id = useId()

	const update = (next: typeof rows) => {
		setRows(next)
		onChange(next.map(r => r.value).filter(Boolean))
	}
	const add = () => {
		const key = Math.max(-1, ...rows.map(r => r.key)) + 1
		setAdded(key)
		setRows([...rows, { key, value: '' }])
	}
	return (
		<div className={css.field} role="group" aria-label={label}>
			<span>{label}</span>
			{rows.map((row, i) => (
				<div key={row.key} className={css.pair}>
					<FilteredInput {...rest} label={`${label} ${i + 1}`} disabled={disabled} autoFocus={row.key === added} value={row.value} describedBy={id}
						invalid={error?.key === row.key} onError={text => setError(text ? { key: row.key, text } : undefined)}
						onChange={value => update(rows.map(r => r.key === row.key ? { ...r, value } : r))}
						onEnter={() => { if (row.value) add() }} />
					{!disabled && <IconButton icon={X} label={t.config.removeItem(row.value || label)} onClick={() => update(rows.filter(r => r.key !== row.key))} />}
				</div>
			))}
			{!disabled && <div><Button icon={Plus} onClick={add}>{addLabel}</Button></div>}
			<Message id={id} error={error?.text} help={help} />
		</div>
	)
}
