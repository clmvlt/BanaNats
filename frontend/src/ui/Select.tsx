import { Check, ChevronDown } from 'lucide-react'
import { Select as RSelect } from 'radix-ui'
import type { CSSProperties } from 'react'
import { cx } from './cx'
import { useEnv } from './env'
import css from './ui.module.css'

interface Props<T extends string> {
	value: T
	options: readonly (readonly [T, string])[]
	onChange: (value: T) => void
	disabled?: boolean
	style?: CSSProperties
	className?: string
	'aria-label'?: string
}

// Radix refuse une valeur vide, que certaines listes utilisent pour dire aucun choix
const encode = (value: string) => `=${value}`

/** Menu déroulant : la liste s'aligne sur le champ et prend sa largeur. */
export function Select<T extends string>({ value, options, onChange, disabled, className, ...rest }: Props<T>) {
	const env = useEnv()
	return (
		<RSelect.Root value={encode(value)} disabled={disabled} onValueChange={next => onChange(next.slice(1) as T)}>
			<RSelect.Trigger {...rest} className={cx(css.select, className)}>
				<span className={css.selectValue}><RSelect.Value>{options.find(([v]) => v === value)?.[1] ?? value}</RSelect.Value></span>
				<RSelect.Icon className={css.selectIcon}><ChevronDown size={16} /></RSelect.Icon>
			</RSelect.Trigger>
			<RSelect.Portal>
				<RSelect.Content {...env} className={css.menu} position="popper" sideOffset={4} collisionPadding={8}>
					<RSelect.Viewport>
						{options.map(([v, label]) => (
							<RSelect.Item key={v} value={encode(v)} className={css.menuItem}>
								<RSelect.ItemText>{label}</RSelect.ItemText>
								<RSelect.ItemIndicator className={css.selectIcon}><Check size={15} /></RSelect.ItemIndicator>
							</RSelect.Item>
						))}
					</RSelect.Viewport>
				</RSelect.Content>
			</RSelect.Portal>
		</RSelect.Root>
	)
}
