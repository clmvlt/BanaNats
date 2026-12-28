import { expect, test } from 'vitest'
import { currentTab, layoutFromList, readLayout, tabId, tabsOf, zoneOf, zonesOf, type Tab } from './layout'

const A: Tab = { kind: 'stream', conn: 'c1', name: 'A' }, B: Tab = { kind: 'stream', conn: 'c1', name: 'B' }, send: Tab = { kind: 'send', conn: 'c1' }
const id = (tab: Tab) => tabId(tab.kind, tab.conn, tab.name)
const split = readLayout({ version: 1, root: { type: 'split', orientation: 'horizontal', children: [
	{ type: 'tabset', id: 'left', tabs: [{ id: id(A), data: A }] },
	{ type: 'tabset', id: 'right', selectedId: id(send), tabs: [{ id: id(B), data: B }, { id: id(send), data: send }] },
] } })

test("les onglets d'avant l'affichage partagé sont repris", () => {
	const layout = layoutFromList([A, B], id(B))
	expect(zonesOf(layout)).toHaveLength(1)
	expect(tabsOf(layout).map(tab => tab.title)).toEqual(['A', 'B'])
	expect(currentTab(layout)).toBe(id(B))
})
test('chaque zone garde son onglet affiché', () => {
	expect(zonesOf(split).map(zone => zone.id)).toEqual(['left', 'right'])
	expect(zoneOf(split, id(B))?.id).toBe('right')
	expect(currentTab(split, 'right')).toBe(id(send))
	expect(currentTab(split, 'disparue')).toBe(id(A))
})
test('une disposition illisible ou un écran inconnu ne bloque pas le démarrage', () => {
	expect(tabsOf(readLayout('abîmé'))).toEqual([])
	expect(currentTab(readLayout(undefined))).toBeNull()
	expect(tabsOf(readLayout({ version: 1, root: { type: 'tabset', tabs: [{ id: 'x', data: { kind: 'disparu' } }, { id: id(A), data: A }] } })).map(tab => tab.id)).toEqual([id(A)])
})
