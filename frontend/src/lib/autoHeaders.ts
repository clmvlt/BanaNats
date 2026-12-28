import { headerError, type HeaderRow } from './headers'

export type AutoKind = 'uuid' | 'date'
/** En-tête ajouté à chaque envoi. Sans `subject`, il vaut pour tous. */
export interface AutoHeader { name: string, kind: AutoKind, subject: string }

/** Les jokers de NATS : * vaut un segment, > vaut un ou plusieurs segments finaux. */
export function subjectMatches(pattern: string, subject: string): boolean {
	const wanted = pattern.split('.'), parts = subject.split('.')
	for (const [i, part] of wanted.entries()) {
		if (part === '>') return parts.length > i
		if (i >= parts.length || (part !== '*' && part !== parts[i])) return false
	}
	return wanted.length === parts.length
}

const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase()

/** Règles utiles pour ce message : un en-tête déjà saisi à la main l'emporte. */
export const activeRules = (rules: AutoHeader[], subject: string, rows: HeaderRow[] = []) => rules.filter((rule, i) =>
	rule.name.trim() && !headerError({ name: rule.name, value: '' })
	&& (!rule.subject.trim() || subjectMatches(rule.subject.trim(), subject.trim()))
	&& !rows.some(row => same(row.name, rule.name))
	&& rules.findIndex(other => same(other.name, rule.name) && (!other.subject.trim() || subjectMatches(other.subject.trim(), subject.trim()))) === i)

/** `crypto.randomUUID` manque quand l'app est servie en HTTP sur le réseau. */
export function uuid4(): string {
	const bytes = crypto.getRandomValues(new Uint8Array(16))
	bytes[6] = bytes[6] & 0x0f | 0x40
	bytes[8] = bytes[8] & 0x3f | 0x80
	return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('').replace(/^(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-')
}

/** À appeler au moment de l'envoi : chaque message reçoit ses propres valeurs. */
export const autoRows = (rules: AutoHeader[]): HeaderRow[] =>
	rules.map(({ name, kind }) => ({ name, value: kind === 'uuid' ? uuid4() : new Date().toISOString() }))
