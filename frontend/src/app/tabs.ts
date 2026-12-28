import type { WorkspaceImperativeHandle } from 'react-resizable-panels'
import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { currentTab, layoutFromList, readLayout, tabId, tabNode, tabsOf, zoneOf, type Layout, type Tab, type TabKind } from './layout'

interface TabState {
	/** Zones et onglets, tels que l'espace de travail les a enregistrés. */
	layout: Layout
	/** Onglet utilisé en dernier : un nouvel onglet s'ouvre dans la même zone. */
	active: string | null
	expanded: string[]
}
type Saved = Partial<TabState> & { tabs?: Tab[] }

export const useTabs = create<TabState>()(persist((): TabState => ({ layout: readLayout(null), active: null, expanded: [] }), {
	name: 'bananats-tabs',
	merge: (saved, initial) => {
		const { layout, tabs, active = null, expanded = [] } = (saved ?? {}) as Saved
		const restored = tabs && !layout ? layoutFromList(tabs, active) : readLayout(layout)
		return { ...initial, expanded, layout: restored, active: zoneOf(restored, active) ? active : currentTab(restored) }
	},
}))

type Workspace = WorkspaceImperativeHandle<Tab>
let workspace: Workspace | null = null
export const attachWorkspace = (handle: Workspace | null) => { workspace = handle }

/** Zone utilisée en dernier. */
let zoneId: string | undefined

/** Reprend la disposition de l'espace de travail ; `wanted` y devient l'onglet courant. */
function sync(wanted = useTabs.getState().active) {
	if (!workspace) return
	const layout = workspace.getModel()
	// l'onglet courant est toujours visible : fermé ou recouvert, il cède la place à celui de sa zone
	const active = zoneOf(layout, wanted)?.selectedId ?? currentTab(layout, zoneId)
	zoneId = zoneOf(layout, active)?.id
	useTabs.setState({ layout, active })
}
export const layoutChanged = (byUser: boolean) => sync(byUser && workspace ? currentTab(workspace.getModel(), zoneId) : undefined)

/** L'utilisateur agit dans une zone : elle devient la zone courante. */
export function zoneTouched(target: EventTarget) {
	const id = target instanceof Element && target.closest<HTMLElement>('[data-tabset-id]')?.dataset.tabsetId
	if (!workspace || !id || id === zoneId) return
	zoneId = id
	sync(currentTab(workspace.getModel(), id))
}

/** Ouvre un onglet dans la zone courante, ou revient dessus s'il existe déjà. */
export function openTab(kind: TabKind, conn?: string, name?: string) {
	if (!workspace) return
	const id = tabId(kind, conn, name)
	const layout = workspace.getModel()
	if (zoneOf(layout, id)) workspace.selectTab(id)
	else workspace.addTab(tabNode({ kind, conn, name }), { tabsetId: zoneOf(layout, useTabs.getState().active)?.id })
	sync(id)
}

export function closeTabs(match: (tab: Tab) => boolean) {
	if (!workspace) return
	const closing = tabsOf(workspace.getModel()).filter(tab => match(tab.data))
	for (const tab of closing) workspace.closeTab(tab.id)
	if (closing.length) sync()
}

/** Place l'onglet affiché d'une zone dans une nouvelle zone, à côté ou en dessous. */
export function splitZone(zoneId: string, region: 'right' | 'bottom') {
	const id = workspace && currentTab(workspace.getModel(), zoneId)
	if (!workspace || !id) return
	workspace.moveTab(id, { tabsetId: zoneId, region })
	sync(id)
}

export const toggleExpanded = (conn: string) => useTabs.setState(s => ({
	expanded: s.expanded.includes(conn) ? s.expanded.filter(id => id !== conn) : [...s.expanded, conn],
}))
export const expand = (conn: string) => useTabs.setState(s => s.expanded.includes(conn) ? s : { expanded: [...s.expanded, conn] })
