import type { Auth, AuthMode, Connection } from '@/api/types'

export const newAuth = (mode: AuthMode, active = false): Auth => ({ active, mode, username: '', password: '', token: '', jwt: '', n_key_seed: '', creds: '' })

export const newConnection = (): Connection => ({
	id: '', name: '', hosts: ['nats://127.0.0.1:4222'], inbox_prefix: '', subscriptions: [], auth: [],
	tls_auth: { enabled: false, cert_path: '', key_path: '', ca_path: '', handshake_first: false },
	metrics: { http_source: { active: false, url: '' }, nats_source: { active: false, auth: newAuth('auth_user_password') } },
	metadata: null,
})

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
