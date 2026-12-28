import { t } from '@/i18n/fr'
import { Select } from '@/ui'
import { styles } from './styles'

interface Schema { id?: string, name: string, error?: string }

export interface SchemaBarProps {
	/** Extension des fichiers attendus, pour l'aide quand il n'y en a aucun. */
	extension: '.proto' | '.cddl'
	schemas: Schema[]
	schemaId: string
	types: string[]
	type: string
	loading: boolean
	onSchema: (id: string) => void
	onType: (type: string) => void
	onReload: () => void
	onDetect?: () => void
	onDone?: () => void
}

/** Choix du schéma et du type sous lesquels lire ou écrire un contenu. */
export function SchemaBar({ extension, schemas, schemaId, types, type, loading, onSchema, onType, onReload, onDetect, onDone }: SchemaBarProps) {
	return (
		<div style={styles.controlsCompact}>
			{schemas.length === 0
				? <span style={styles.noSchemasMessage}>{t.payload.noSchemas(extension)}</span>
				: (
					<Select aria-label={t.payload.schema} style={{ width: 220 }} value={schemaId} disabled={loading} onChange={onSchema}
						options={[['', t.payload.pickSchema], ...schemas.map(s => [s.id || s.name, s.error ? `${s.name} ${t.payload.schemaError}` : s.name] as const)]} />
				)}
			{schemaId && types.length > 0 && (
				<Select aria-label={t.payload.type} style={{ width: 220 }} value={type} onChange={onType} options={[['', t.payload.pickType], ...types.map(name => [name, name] as const)]} />
			)}
			{schemas.length > 0 && onDetect && <button type="button" style={styles.buttonSmall} onClick={onDetect}>{t.payload.detect}</button>}
			<button type="button" style={styles.buttonSmall} disabled={loading} onClick={onReload}>{t.payload.reload}</button>
			{onDone && <button type="button" style={styles.buttonSmall} onClick={onDone}>{t.payload.done}</button>}
		</div>
	)
}

/** Schéma retenu, replié sur une ligne. */
export function SchemaHeader({ schema, type, valid, onChange }: { schema: string, type: string, valid?: boolean, onChange: () => void }) {
	return (
		<div style={styles.schemaHeader}>
			<span style={styles.schemaText}>{schema} › {type}</span>
			<span>
				{valid && <span style={styles.validBadge}>{t.payload.matches} </span>}
				<button type="button" style={styles.buttonSmall} onClick={onChange}>{t.payload.change}</button>
			</span>
		</div>
	)
}

/** Pourquoi un contenu n'a pas pu être lu, avec ses premiers octets. */
export function DecodeError({ errors, title, payload }: { errors: string[], title?: string, payload: string }) {
	return (
		<div style={styles.errorContainer} role="alert">
			{title}
			{errors.map((error, i) => <div key={i}>{error}</div>)}
			<details style={styles.debugInfo}>
				<summary>{t.payload.details}</summary>
				<div>{t.payload.size(payload.length)}</div>
				<div>{t.payload.start(Array.from(payload.slice(0, 16), c => c.charCodeAt(0).toString(16).padStart(2, '0')).join(' '))}</div>
			</details>
		</div>
	)
}
