import { PanelBottom, PanelRight, X } from 'lucide-react'
import type { ReactNode, WheelEvent } from 'react'
import { Separator, TabCloseButton, useParentTabset, Workspace, type KeyboardMoveAnnouncementArgs, type TabNode, type TabRenderProps, type TabsetNode, type WorkspaceClassNames } from 'react-resizable-panels'
import { useConnection } from '@/features/connections/ConnectionTag'
import { t } from '@/i18n/fr'
import { cx, IconButton } from '@/ui'
import { envProps } from '@/ui/env'
import css from './app.module.css'
import { KINDS } from './kinds'
import type { Tab } from './layout'
import { attachWorkspace, layoutChanged, splitZone, useTabs, zoneTouched } from './tabs'

function TabLabel({ tab, tabProps }: { tab: TabNode<Tab>, tabProps: TabRenderProps }) {
	const { kind, conn, name } = tab.data
	const { icon: Icon, label } = KINDS[kind]
	const { name: connection, color } = useConnection(conn) ?? {}
	const env = envProps(color)
	const current = useTabs(s => s.active === tab.id)
	return (
		<div {...tabProps} {...env} style={{ ...tabProps.style, ...env.style }} className={cx(tabProps.className, current && css.tabActive)} title={[connection, label, name].filter(Boolean).join(' › ')}
			// quand les onglets débordent, le défilement automatique de la molette avalerait le clic
			onMouseDown={e => { if (e.button === 1) e.preventDefault() }}
			onAuxClick={e => { if (e.button === 1) e.currentTarget.querySelector('button')?.click() }}>
			<Icon size={14} /><span>{tab.title}</span>{connection && <small>{connection}</small>}
			<TabCloseButton className={css.tabClose} aria-label={t.app.closeTab(tab.title ?? label)}><X size={14} /></TabCloseButton>
		</div>
	)
}

function ZoneButtons({ alone }: { alone: boolean }) {
	const zone = useParentTabset<Tab>()
	if (!zone || alone) return null
	return (
		<>
			<IconButton icon={PanelRight} label={t.app.splitRight} onClick={() => splitZone(zone.id, 'right')} />
			<IconButton icon={PanelBottom} label={t.app.splitBottom} onClick={() => splitZone(zone.id, 'bottom')} />
		</>
	)
}

const classNames: WorkspaceClassNames<Tab> = {
	tabset: css.zone, header: css.tabbar, tabList: css.tabList, tab: css.tab, toolbar: css.zoneButtons,
	tabPanels: css.panes, tabContent: css.pane, dropIndicator: css.dropHere, dragPreview: css.dragged,
}
const renderTab = (tab: TabNode<Tab>, props: TabRenderProps) => <TabLabel tab={tab} tabProps={props} />
const renderToolbar = (zone: TabsetNode<Tab>) => <ZoneButtons alone={zone.tabs.length < 2} />
const renderSeparator = () => <Separator className={css.zoneSeparator} aria-label={t.common.resize} />

function announce({ type, tab, targetIndex, targetCount }: KeyboardMoveAnnouncementArgs<Tab>): string {
	switch (type) {
		case 'start': return t.app.moveStart(tab.title ?? tab.id)
		case 'target': return t.app.moveTarget(targetIndex + 1, targetCount)
		case 'drop': return t.app.moveDone
		case 'cancel': return t.app.moveCancelled
	}
}

/** La molette fait défiler les onglets quand ils débordent. */
function scrollTabs(e: WheelEvent) {
	const list = (e.target as Element).closest('[data-tab-list]')
	if (list) list.scrollLeft += e.deltaY
}

/** Onglets répartis en zones que l'on déplace à la souris : à gauche, à droite, en haut ou en bas. */
export function TabWorkspace({ renderContent, empty }: { renderContent: (tab: TabNode<Tab>) => ReactNode, empty: () => ReactNode }) {
	return (
		<div className={css.workspace} onPointerDownCapture={e => zoneTouched(e.target)} onFocusCapture={e => zoneTouched(e.target)} onWheel={scrollTabs}>
			<Workspace<Tab> id="tabs" className={css.fill} classNames={classNames} defaultModel={useTabs.getState().layout} workspaceRef={attachWorkspace}
				onModelChanged={(_, { isUserInteraction }) => layoutChanged(isUserInteraction)}
				lazyTabContent tabRemovalSelectionBehavior="recent" tabsetMinWidth="260px" tabsetMinHeight="140px"
				renderTab={renderTab} renderTabContent={renderContent} renderTabsetToolbar={renderToolbar} renderEmptyTabset={empty} renderSeparator={renderSeparator}
				getKeyboardMoveAnnouncement={announce} />
		</div>
	)
}
