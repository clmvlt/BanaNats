import { Plus, X } from 'lucide-react'
import { t } from '@/i18n/fr'
import type { AutoHeader } from '@/lib/autoHeaders'
import { headerError } from '@/lib/headers'
import { usePrefs } from '@/lib/prefs'
import { Button, css, IconButton, Input, Select } from '@/ui'

const h = t.headers

/** Réglage des en-têtes ajoutés à chaque envoi. */
export function AutoHeadersField() {
	const rules = usePrefs(s => s.autoHeaders)
	const save = (autoHeaders: AutoHeader[]) => usePrefs.setState({ autoHeaders })
	const set = (index: number, change: Partial<AutoHeader>) => save(rules.map((rule, i) => i === index ? { ...rule, ...change } : rule))
	return (
		<div className={css.field} role="group" aria-label={h.auto}>
			{rules.map((rule, i) => {
				const error = rule.name ? headerError({ name: rule.name, value: '' }) : undefined
				return (
					<div key={i}>
						<div className={css.autoHeaderRow}>
							<Input className={css.mono} value={rule.name} placeholder={h.name} aria-label={`${h.name} ${i + 1}`} aria-invalid={!!error} onChange={e => set(i, { name: e.target.value })} />
							<Select aria-label={`${h.value} ${i + 1}`} value={rule.kind} options={[['uuid', h.kinds.uuid], ['date', h.kinds.date]]} onChange={kind => set(i, { kind })} />
							<Input className={css.mono} value={rule.subject} placeholder={h.allSubjects} aria-label={`${t.messages.subject} ${i + 1}`} onChange={e => set(i, { subject: e.target.value })} />
							<IconButton icon={X} label={h.remove(rule.name)} onClick={() => save(rules.filter((_, j) => j !== i))} />
						</div>
						{error && <span role="alert" className={css.error}>{error}</span>}
					</div>
				)
			})}
			<div><Button icon={Plus} onClick={() => save([...rules, { name: '', kind: 'uuid', subject: '' }])}>{h.add}</Button></div>
		</div>
	)
}
