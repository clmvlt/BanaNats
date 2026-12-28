import { useState, type ReactNode } from 'react'
import type { Config } from '@/api/types'
import { t } from '@/i18n/fr'
import { BYTES, NS, splitBytes, splitDuration, type ByteUnit, type DurationUnit } from '@/lib/format'
import { Button, css, DetailPanel, Field, Input, Select, SwitchField, Textarea } from '@/ui'
import { CodeEditor } from '@/ui/CodeEditor'
import { FORBIDDEN } from './chars'
import { ListField, NameField } from './inputs'

export interface ConfigField {
	key: string
	label: string
	kind: 'text' | 'number' | 'duration' | 'bytes' | 'switch' | 'select' | 'name' | 'subjects' | 'map' | 'datetime'
	help?: string
	placeholder?: string
	/** Pour `name` : caractère refusé à la saisie. */
	forbidden?: RegExp
	options?: readonly (readonly [string, string])[]
	/** NATS refuse de modifier ce champ après la création. */
	createOnly?: boolean
	/** Valeur envoyée quand le champ est vide : -1 pour illimité dans les limites de stream. */
	empty?: number
	showIf?: (config: Config) => boolean
}
export interface ConfigSection {
	title: string
	fields: ConfigField[]
	/** Champs essentiels : un par ligne, sur toute la largeur. */
	stacked?: boolean
}

const text = (v: unknown) => v == null ? '' : String(v)
const isEmpty = (v: unknown, field: ConfigField) => v == null || v === 0 || v === field.empty

/** Nombre accompagné d'une unité ; vide, il prend la valeur `empty` du champ. */
function UnitInput<U extends string>({ field, value, units, split, disabled, onChange }: {
	field: ConfigField, value: unknown, units: Record<U, number>, split: (n: number) => { value: number, unit: U }, disabled: boolean, onChange: (v: number) => void
}) {
	const initial = isEmpty(value, field) ? null : split(Number(value))
	const [unit, setUnit] = useState<U>(initial?.unit ?? (Object.keys(units)[1] as U))
	const shown = isEmpty(value, field) ? '' : String(Number(value) / units[unit])
	return (
		<div className={css.pair}>
			<Input type="number" min={0} step="any" value={shown} disabled={disabled} placeholder={t.config.none} aria-label={field.label}
				onChange={e => onChange(e.target.value === '' ? field.empty ?? 0 : Math.round(Number(e.target.value) * units[unit]))} />
			<Select value={unit} disabled={disabled} aria-label={t.config.unit(field.label)} options={(Object.keys(units) as U[]).map(u => [u, u] as const)}
				onChange={next => {
					if (shown !== '') onChange(Math.round(Number(shown) * units[next]))
					setUnit(next)
				}} />
		</div>
	)
}

/** Zone de texte qui garde la frappe telle quelle : `parse` retirerait sinon les lignes en cours de saisie. */
function LinesInput({ initial, disabled, parse, onChange, placeholder }: { initial: string, disabled: boolean, parse: (s: string) => unknown, onChange: (v: unknown) => void, placeholder?: string }) {
	const [draft, setDraft] = useState(initial)
	return <Textarea rows={3} value={draft} disabled={disabled} placeholder={placeholder} onChange={e => { setDraft(e.target.value); onChange(parse(e.target.value)) }} />
}

const parseLines = (s: string) => s.split('\n').map(l => l.trim()).filter(Boolean)
export const parseMap = (s: string) => Object.fromEntries(parseLines(s).map(l => {
	const i = l.indexOf('=')
	return i < 0 ? [l, ''] : [l.slice(0, i).trim(), l.slice(i + 1).trim()]
}))
export const showMap = (v: unknown) => Object.entries((v ?? {}) as Record<string, string>).map(([k, x]) => `${k}=${x}`).join('\n')

function toLocalInput(v: unknown) {
	const d = new Date(text(v))
	return isNaN(d.getTime()) || d.getFullYear() < 1970 ? '' : new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19)
}

function FieldInput({ field, config, editing, onChange }: { field: ConfigField, config: Config, editing: boolean, onChange: (v: unknown) => void }) {
	const value = config[field.key]
	const disabled = editing && !!field.createOnly
	const help = [field.help, disabled && t.config.createOnly].filter(Boolean).join(' ') || undefined
	const wrap = (input: ReactNode) => <Field label={field.label} help={help}>{input}</Field>
	switch (field.kind) {
		case 'switch': return <SwitchField label={field.label} help={help} checked={!!value} disabled={disabled} onChange={onChange} />
		case 'select': return wrap(<Select value={text(value)} options={field.options ?? []} disabled={disabled} onChange={onChange} />)
		case 'text': return wrap(<Input value={text(value)} disabled={disabled} onChange={e => onChange(e.target.value)} />)
		case 'number': return wrap(<Input type="number" min={0} value={isEmpty(value, field) ? '' : text(value)} disabled={disabled} placeholder={t.config.none}
			onChange={e => onChange(e.target.value === '' ? field.empty ?? 0 : Math.round(Number(e.target.value)))} />)
		case 'datetime': return wrap(<Input type="datetime-local" step={1} value={toLocalInput(value)} disabled={disabled}
			onChange={e => onChange(e.target.value ? new Date(e.target.value).toISOString() : undefined)} />)
		case 'name': return <NameField label={field.label} help={help} placeholder={field.placeholder} forbidden={field.forbidden ?? FORBIDDEN.name} disabled={disabled} value={text(value)} onChange={onChange} />
		case 'subjects': return <ListField label={field.label} help={help} placeholder={field.placeholder} addLabel={t.config.addSubject} forbidden={FORBIDDEN.subject} disabled={disabled} initial={(value ?? []) as string[]} onChange={onChange} />
		case 'map': return wrap(<LinesInput initial={showMap(value)} disabled={disabled} parse={parseMap} onChange={onChange} placeholder="cle=valeur" />)
		case 'duration': return wrap(<UnitInput<DurationUnit> field={field} value={value} units={NS} split={splitDuration} disabled={disabled} onChange={onChange} />)
		case 'bytes': return wrap(<UnitInput<ByteUnit> field={field} value={value} units={BYTES} split={splitBytes} disabled={disabled} onChange={onChange} />)
	}
}

interface Props {
	title: string
	sections: ConfigSection[]
	initial: Config
	editing: boolean
	busy: boolean
	onSave: (config: Config) => void
	onClose?: () => void
	/** Champ obligatoire. */
	required: string
}

/**
 * Formulaire de configuration NATS, avec le JSON complet pour les options avancées.
 * Il part de la configuration existante : les champs qu'il n'affiche pas sont conservés.
 */
export function ConfigForm({ title, sections, initial, editing, busy, onSave, onClose, required }: Props) {
	const [config, setConfig] = useState<Config>(initial)
	const [json, setJson] = useState<string | null>(null)
	const [jsonError, setJsonError] = useState<string | null>(null)
	// remonte les champs qui gardent leur propre brouillon
	const [resetCount, setReset] = useState(0)

	const editJson = (value: string) => {
		setJson(value)
		try {
			const parsed: unknown = JSON.parse(value)
			if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) throw new Error(t.config.notObject)
			setConfig(parsed as Config)
			setJsonError(null)
		} catch (e) {
			setJsonError(String(e))
		}
	}
	const dirty = JSON.stringify(config) !== JSON.stringify(initial)
	const ready = !!text(config[required]).trim() && !jsonError && (!editing || dirty)

	return (
		<DetailPanel title={title} onClose={onClose}
			actions={<Button variant="ghost" aria-pressed={json !== null} disabled={!!jsonError}
				onClick={() => setJson(json === null ? JSON.stringify(config, null, 2) : null)}>{json === null ? t.config.asJson : t.config.asForm}</Button>}
			footer={<>
				{editing && <Button disabled={!dirty && !jsonError} onClick={() => { setConfig(initial); setJsonError(null); setJson(json === null ? null : JSON.stringify(initial, null, 2)); setReset(n => n + 1) }}>{t.common.reset}</Button>}
				<Button variant="primary" busy={busy} disabled={!ready} onClick={() => onSave(config)}>{editing ? t.common.save : t.common.create}</Button>
			</>}>
			{json !== null
				? <>{jsonError && <p className={css.note}>{jsonError}</p>}<div className={css.editor}><CodeEditor language="json" value={json} onChange={editJson} /></div></>
				: sections.map(section => {
					const fields = section.fields.filter(f => !f.showIf || f.showIf(config))
					return fields.length > 0 && (
						<section key={section.title} className={css.section}>
							<h3>{section.title}</h3>
							<div className={section.stacked ? css.stacked : css.grid2}>
								{fields.map(f => <FieldInput key={`${f.key}-${resetCount}`} field={f} config={config} editing={editing} onChange={v => setConfig(c => ({ ...c, [f.key]: v }))} />)}
							</div>
						</section>
					)
				})}
		</DetailPanel>
	)
}
