import { useState } from 'react'
import { connections as api } from '@/api'
import type { Auth, AuthMode, Connection } from '@/api/types'
import { t } from '@/i18n/fr'
import { queryClient, useAction } from '@/lib/query'
import { link, useSessions } from '@/lib/socket'
import { Button, css, DetailPanel, Field, Input, Select, SwitchField, Textarea } from '@/ui'
import { ColorField } from './ColorField'
import { activeAuth, editActiveAuth, metricsSource, newConnection, selectAuth, selectMetrics } from './model'

const c = t.connections
const MODES = Object.entries(c.modes) as [AuthMode, string][]

function AuthFields({ auth, onChange }: { auth: Auth, onChange: (change: Partial<Auth>) => void }) {
	const text = (key: 'username' | 'creds', label: string, help?: string) =>
		<Field label={label} help={help}><Input value={auth[key]} onChange={e => onChange({ [key]: e.target.value })} /></Field>
	const secret = (key: 'password' | 'token' | 'n_key_seed', label: string) =>
		<Field label={label}><Input type="password" autoComplete="new-password" value={auth[key]} onChange={e => onChange({ [key]: e.target.value })} /></Field>
	const jwt = <Field label={c.jwt}><Textarea rows={3} value={auth.jwt} onChange={e => onChange({ jwt: e.target.value })} /></Field>
	switch (auth.mode) {
		case 'auth_token': return secret('token', c.token)
		case 'auth_user_password': return <>{text('username', c.username)}{secret('password', c.password)}</>
		case 'auth_nkey': return <>{text('username', c.nkeyPublic)}{secret('n_key_seed', c.nkeySeed)}</>
		case 'auth_jwt': return <>{jwt}{secret('n_key_seed', c.nkeySeed)}</>
		case 'auth_jwt_bearer': return jwt
		case 'auth_creds_file': return text('creds', c.creds, c.pathHelp)
		default: return null
	}
}

/** Création ou modification d'une connexion. */
export function ConnectionForm({ connection, onSaved, onClose }: { connection?: Connection, onSaved?: (c: Connection) => void, onClose?: () => void }) {
	const [initial] = useState(() => connection ?? newConnection())
	const [draft, setDraft] = useState(initial)
	const [hosts, setHosts] = useState((initial.hosts ?? []).join('\n'))
	const set = (change: Partial<Connection>) => setDraft(d => ({ ...d, ...change }))
	const setTls = (change: Partial<Connection['tls_auth']>) => set({ tls_auth: { ...draft.tls_auth, ...change } })

	const auth = activeAuth(draft)
	const source = metricsSource(draft)
	const natsAuth = draft.metrics.nats_source.auth
	const setNatsAuth = (change: Partial<Auth>) => set({ metrics: { ...draft.metrics, nats_source: { ...draft.metrics.nats_source, auth: { ...natsAuth, ...change } } } })

	const save = useAction(() => api.save({
		...draft,
		name: draft.name.trim(),
		hosts: hosts.split(/[\s,]+/).filter(Boolean),
	}), {
		done: saved => c.saved(saved.name), failed: c.saveFailed, refresh: [['connections']],
		onSuccess: saved => {
			if (useSessions.getState()[saved.id]) link(saved.id).restart()
			void queryClient.invalidateQueries({ queryKey: [saved.id] })
			onSaved?.(saved)
		},
	})
	const ready = !!draft.name.trim() && !!hosts.trim()

	return (
		<DetailPanel title={connection ? c.settings : c.create} onClose={onClose}
			footer={<Button variant="primary" busy={save.isPending} disabled={!ready} onClick={() => save.mutate()}>{connection ? t.common.save : t.common.create}</Button>}>
			<section className={css.section}>
				<h3>{t.fields.general}</h3>
				<div className={css.stacked}>
					<Field label={t.fields.name}><Input autoFocus={!connection} value={draft.name} onChange={e => set({ name: e.target.value })} /></Field>
					<ColorField value={draft.color} onChange={color => set({ color })} />
					<Field label={c.hosts} help={c.hostsHelp}><Textarea rows={2} value={hosts} onChange={e => setHosts(e.target.value)} /></Field>
					<Field label={c.inbox} help={c.inboxHelp}><Input value={draft.inbox_prefix} onChange={e => set({ inbox_prefix: e.target.value })} /></Field>
				</div>
			</section>
			<section className={css.section}>
				<h3>{c.auth}</h3>
				<div className={css.grid2}>
					<Field label={c.authMode}><Select value={auth.mode || 'auth_none'} options={MODES} onChange={mode => set({ auth: selectAuth(draft.auth, mode) })} /></Field>
					<AuthFields auth={auth} onChange={change => set({ auth: editActiveAuth(draft.auth, change) })} />
				</div>
			</section>
			<section className={css.section}>
				<h3>{c.tls}</h3>
				<SwitchField label={c.tlsEnabled} checked={draft.tls_auth.enabled} onChange={enabled => setTls({ enabled })} />
				{draft.tls_auth.enabled && (
					<div className={css.grid2}>
						<Field label={c.ca} help={c.pathHelp}><Input value={draft.tls_auth.ca_path} onChange={e => setTls({ ca_path: e.target.value })} /></Field>
						<Field label={c.cert}><Input value={draft.tls_auth.cert_path} onChange={e => setTls({ cert_path: e.target.value })} /></Field>
						<Field label={c.key}><Input value={draft.tls_auth.key_path} onChange={e => setTls({ key_path: e.target.value })} /></Field>
						<SwitchField label={c.handshakeFirst} checked={draft.tls_auth.handshake_first} onChange={handshake_first => setTls({ handshake_first })} />
					</div>
				)}
			</section>
			<section className={css.section}>
				<h3>{c.metrics}</h3>
				<div className={css.grid2}>
					<Field label={c.metricsSource}><Select value={source} options={[['none', c.metricsNone], ['http', c.metricsHttp], ['nats', c.metricsNats]]} onChange={s => set({ metrics: selectMetrics(draft, s) })} /></Field>
					{source === 'http' && <Field label={c.metricsUrl} help={c.metricsUrlHelp}><Input value={draft.metrics.http_source.url} onChange={e => set({ metrics: { ...draft.metrics, http_source: { active: true, url: e.target.value } } })} /></Field>}
					{source === 'nats' && <>
						<Field label={c.authMode}><Select value={natsAuth.mode || 'auth_none'} options={MODES} onChange={mode => setNatsAuth({ mode, active: true })} /></Field>
						<AuthFields auth={natsAuth} onChange={setNatsAuth} />
					</>}
				</div>
			</section>
		</DetailPanel>
	)
}
