import { expect, test } from 'vitest'
import { activeAuth, editActiveAuth, metricsSource, moveId, newConnection, orderConnections, selectAuth, selectMetrics, sortConnections } from './model'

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
test("les connexions sont triées par nom, quel que soit l'ordre reçu", () => {
	const list = [['4', 'Test'], ['3', 'serveur 10'], ['2', 'Dev'], ['5', 'Serveur 2'], ['1', 'Dev'], ['6', 'écurie']].map(([id, name]) => ({ ...newConnection(), id, name }))
	for (const received of [list, [...list].reverse()]) expect(sortConnections(received).map(c => c.id)).toEqual(['1', '2', '6', '5', '3', '4'])
})
test("l'ordre choisi passe avant le tri, et une nouvelle connexion va à la fin", () => {
	const list = ['a', 'b', 'c', 'd'].map(id => ({ ...newConnection(), id, name: id }))
	const ids = (order: string[]) => orderConnections(list, order).map(c => c.id).join('')
	expect(ids([])).toBe('abcd')
	expect(ids(['c', 'supprimée', 'a'])).toBe('cabd')
	expect(moveId(['a', 'b', 'c'], 'a', 2)).toEqual(['b', 'c', 'a'])
	expect(moveId(['a', 'b', 'c'], 'c', 0)).toEqual(['c', 'a', 'b'])
	expect(moveId(['a', 'b', 'c'], 'b', 1)).toEqual(['a', 'b', 'c'])
})
