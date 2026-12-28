import { expect, test } from 'vitest'
import { activeAuth, editActiveAuth, metricsSource, newConnection, selectAuth, selectMetrics } from './model'

test("changer de méthode d'authentification garde les identifiants des autres", () => {
	let auth = editActiveAuth(selectAuth(null, 'auth_token'), { token: 'x' })
	auth = editActiveAuth(selectAuth(auth, 'auth_user_password'), { username: 'u' })
	expect(auth.filter(a => a.active).map(a => a.mode)).toEqual(['auth_user_password'])
	auth = selectAuth(auth, 'auth_none')
	expect(auth.some(a => a.active)).toBe(false)
	expect(activeAuth({ ...newConnection(), auth }).mode).toBe('auth_none')
	expect(activeAuth({ ...newConnection(), auth: selectAuth(auth, 'auth_token') }).token).toBe('x')
})
test('une seule source de métriques est active', () => {
	const connection = newConnection()
	for (const source of ['http', 'nats', 'none'] as const) expect(metricsSource({ ...connection, metrics: selectMetrics(connection, source) })).toBe(source)
})
