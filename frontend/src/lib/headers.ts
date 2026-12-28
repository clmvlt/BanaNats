import { t } from '@/i18n/fr'

/** Lit une ligne Nom: valeur par en-tête ; un nom répété cumule ses valeurs. */
export function parseHeaders(text: string): Record<string, string[]> {
	const headers: Record<string, string[]> = {}
	for (const line of text.split('\n').map(l => l.trim()).filter(Boolean)) {
		const i = line.indexOf(':')
		const name = line.slice(0, i).trim()
		if (i < 1 || /\s/.test(name)) throw new Error(t.publish.badHeader(line))
		;(headers[name] ??= []).push(line.slice(i + 1).trim())
	}
	return headers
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

export const showHeaders = (headers: Record<string, string[]> | null | undefined) =>
	Object.entries(headers ?? {}).flatMap(([name, values]) => values.map(v => `${name}: ${v}`)).join('\n')
