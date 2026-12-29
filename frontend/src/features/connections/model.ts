import type { Auth, AuthMode, Connection } from '@/api/types'

export const newAuth = (mode: AuthMode, active = false): Auth => ({ active, mode, username: '', password: '', token: '', jwt: '', n_key_seed: '', creds: '' })

export const newConnection = (): Connection => ({
	id: '', name: '', color: '', hosts: ['nats://127.0.0.1:4222'], inbox_prefix: '', subscriptions: [], auth: [],
	tls_auth: { enabled: false, cert_path: '', key_path: '', ca_path: '', handshake_first: false },
	metrics: { http_source: { active: false, url: '' }, nats_source: { active: false, auth: newAuth('auth_user_password') } },
	metadata: null,
})

/** L'API rend les connexions dans un ordre qui change à chaque appel ; l'identifiant départage les noms identiques. */
export const sortConnections = (list: Connection[]) =>
	[...list].sort((a, b) => a.name.localeCompare(b.name, 'fr', { numeric: true, sensitivity: 'base' }) || a.id.localeCompare(b.id))

/** Applique l'ordre choisi par l'utilisateur ; une connexion qu'il n'a jamais rangée va à la fin. */
export function orderConnections(list: Connection[], order: string[]) {
	const rank = (c: Connection) => { const i = order.indexOf(c.id); return i < 0 ? order.length : i }
	return [...list].sort((a, b) => rank(a) - rank(b))
}
/** Place `id` au rang `index`, compté sans lui. */
export function moveId(ids: string[], id: string, index: number) {
	const others = ids.filter(other => other !== id)
	return [...others.slice(0, index), id, ...others.slice(index)]
}

export const activeAuth = (connection: Connection): Auth => connection.auth?.find(a => a.active) ?? newAuth('auth_none', true)

/** Active une méthode sans oublier les identifiants déjà saisis pour les autres. */
export function selectAuth(auths: Auth[] | null, mode: AuthMode): Auth[] {
	const known = auths ?? []
	const all = known.some(a => a.mode === mode) || mode === 'auth_none' ? known : [...known, newAuth(mode)]
	let found = false
	return all.map(a => {
		const active = !found && a.mode === mode
		found ||= active
		return { ...a, active }
	})
}
export const editActiveAuth = (auths: Auth[] | null, change: Partial<Auth>) => (auths ?? []).map(a => a.active ? { ...a, ...change } : a)

export type MetricsSource = 'none' | 'http' | 'nats'
export const metricsSource = ({ metrics }: Connection): MetricsSource =>
	metrics.http_source.active ? 'http' : metrics.nats_source.active ? 'nats' : 'none'
export const selectMetrics = ({ metrics }: Connection, source: MetricsSource): Connection['metrics'] => ({
	http_source: { ...metrics.http_source, active: source === 'http' },
	nats_source: { ...metrics.nats_source, active: source === 'nats' },
})
