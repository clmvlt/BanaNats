import { useId } from 'react'
import { t } from '@/i18n/fr'
import { css, cx } from '@/ui'
import { envProps, isCustom, type Color } from '@/ui/env'

const COLORS = Object.entries(t.connections.colors) as [Color, string][]

/** Couleur proposée à l'ouverture du sélecteur libre. */
const FIRST_CUSTOM = '#8a5a2b'

/** Pastilles à choix unique : la première retire la couleur, la dernière ouvre un sélecteur libre. */
export function ColorField({ value, onChange }: { value: Color, onChange: (color: Color) => void }) {
	const id = useId()
	const custom = isCustom(value)
	return (
		<div className={css.field} role="radiogroup" aria-labelledby={id}>
			<span id={id}>{t.connections.color}</span>
			<div className={css.swatches}>
				{COLORS.map(([color, label]) => (
					<input key={color} type="radio" name={id} className={css.swatch} {...envProps(color)} aria-label={label} title={label}
						checked={(value || '') === color} onChange={() => onChange(color)} />
				))}
				<input type="color" className={cx(css.swatch, css.swatchCustom)} data-custom={custom || undefined} aria-label={t.connections.customColor} title={t.connections.customColor}
					value={custom ? value : FIRST_CUSTOM} onClick={() => { if (!custom) onChange(FIRST_CUSTOM) }} onChange={e => onChange(e.target.value as Color)} />
			</div>
			<span className={css.help}>{t.connections.colorHelp}</span>
		</div>
	)
}
