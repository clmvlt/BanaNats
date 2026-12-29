import { normalizeWorkspaceModel, type TabNode, type TabsetNode, type WorkspaceModel, type WorkspaceNode } from 'react-resizable-panels'
import { KINDS } from './kinds'

export type TabKind =
	| 'home' | 'connection' | 'send' | 'streams' | 'stream' | 'follow' | 'kv' | 'bucket' | 'objects' | 'store'
	| 'journal' | 'settings' | 'about'

export interface Tab { kind: TabKind, conn?: string, name?: string }
export type Layout = WorkspaceModel<Tab>
type Zone = TabsetNode<Tab>

export const tabId = (kind: TabKind, conn?: string, name?: string) => JSON.stringify([kind, conn ?? null, name ?? null])
export const tabNode = (tab: Tab): TabNode<Tab> => ({ id: tabId(tab.kind, tab.conn, tab.name), title: tab.name ?? KINDS[tab.kind].label, data: tab })

/** Relit une disposition enregistrée ; un onglet que cette version ne connaît pas est retiré. */
export const readLayout = (saved: unknown): Layout =>
	normalizeWorkspaceModel<Tab>(saved, { mapTab: tab => tab.data && tab.data.kind in KINDS ? tabNode(tab.data) : null })
	?? normalizeWorkspaceModel<Tab>({ version: 1, root: { type: 'tabset', id: 'main', tabs: [] } })!

/** Avant l'affichage partagé, les onglets formaient une simple liste. */
export const layoutFromList = (tabs: Tab[], active: string | null): Layout =>
	readLayout({ version: 1, root: { type: 'tabset', id: 'main', selectedId: active ?? undefined, tabs: tabs.map(tabNode) } })

export function zonesOf({ root, floating = [] }: Layout): Zone[] {
	const walk = (node: WorkspaceNode<Tab>): Zone[] => node.type === 'tabset' ? [node] : node.children.flatMap(walk)
	return [...walk(root), ...floating.map(zone => ({ ...zone, type: 'tabset' as const }))]
}
export const zoneOf = (layout: Layout, id: string | null) => zonesOf(layout).find(zone => zone.tabs.some(tab => tab.id === id))
export const tabsOf = (layout: Layout) => zonesOf(layout).flatMap(zone => zone.tabs)

/** Onglet courant : celui de la zone utilisée en dernier, sinon de la première. */
export function currentTab(layout: Layout, zoneId?: string): string | null {
	const zones = zonesOf(layout)
	return (zones.find(zone => zone.id === zoneId) ?? zones[0])?.selectedId ?? null
}
