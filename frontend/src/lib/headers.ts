import { t } from '@/i18n/fr'

/** Une valeur d'en-tête ; un nom à plusieurs valeurs donne autant de lignes. */
export interface HeaderRow { name: string, value: string }

const isBlank = (row: HeaderRow) => !row.name.trim() && !row.value.trim()
export const filledRows = (rows: HeaderRow[]) => rows.filter(row => !isBlank(row))

export const toRows = (headers: Record<string, string[]> | null | undefined): HeaderRow[] =>
	Object.entries(headers ?? {}).flatMap(([name, values]) => values.map(value => ({ name, value })))

/** Pourquoi la ligne ne peut pas être envoyée ; une ligne vide est simplement ignorée. */
export function headerError({ name, value }: HeaderRow): string | undefined {
	if (isBlank({ name, value })) return
	if (!name.trim()) return t.headers.noName
	if (/[\s:]/.test(name.trim())) return t.headers.badName
}

/** Regroupe les lignes par nom ; un nom répété cumule ses valeurs. */
export function fromRows(rows: HeaderRow[]): Record<string, string[]> {
	const headers = new Map<string, string[]>()
	for (const row of filledRows(rows)) {
		const error = headerError(row)
		if (error) throw new Error(`${row.name || row.value} : ${error}`)
		const name = row.name.trim()
		headers.set(name, [...headers.get(name) ?? [], row.value.trim()])
	}
	return Object.fromEntries(headers)
}

/** Lignes « Nom: valeur » collées depuis un autre outil ; `null` si le texte est autre chose. */
export function pastedRows(text: string): HeaderRow[] | null {
	const rows = text.split('\n').map(l => l.trim()).filter(Boolean).map(line => {
		const i = line.indexOf(':')
		return { name: line.slice(0, Math.max(i, 0)).trim(), value: line.slice(i + 1).trim() }
	})
	return rows.length && rows.every(row => row.name && !headerError(row)) ? rows : null
}

/** Ajoutés par le serveur à la lecture : ils répètent la fiche et ne font pas partie du message. */
const ADDED = /^Nats-(Stream|Subject|Sequence|Time-Stamp)$/i
/**
 * Consignes données au stream pour le premier envoi. Reprises dans une copie, elles la feraient
 * ignorer comme doublon (Msg-Id), refuser (Expected-*) ou effacer d'autres messages (Rollup).
 */
const ONE_SHOT = /^Nats-(Msg-Id|Rollup|Expected-.+)$/i

const without = (headers: Record<string, string[]> | null | undefined, ...rules: RegExp[]) =>
	Object.fromEntries(Object.entries(headers ?? {}).filter(([name]) => !rules.some(r => r.test(name))))

export const ownHeaders = (headers: Record<string, string[]> | null | undefined) => without(headers, ADDED)
export const copiedHeaders = (headers: Record<string, string[]> | null | undefined) => without(headers, ADDED, ONE_SHOT)
