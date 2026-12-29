import { useQuery } from '@tanstack/react-query'
import { Component, useEffect, type ReactNode } from 'react'
import type { TabNode } from 'react-resizable-panels'
import { connections } from '@/api'
import { AboutView } from '@/features/app/AboutView'
import { JournalView } from '@/features/app/JournalView'
import { SettingsView } from '@/features/app/SettingsView'
import { ConnectionsView } from '@/features/connections/ConnectionsView'
import { ConnectionView } from '@/features/connections/ConnectionView'
import { useConnection } from '@/features/connections/ConnectionTag'
import { FollowView } from '@/features/follow/FollowView'
import { BucketView } from '@/features/kv/BucketView'
import { BucketsView } from '@/features/kv/BucketsView'
import { StoresView } from '@/features/objects/StoresView'
import { StoreView } from '@/features/objects/StoreView'
import { SendView } from '@/features/publish/SendView'
import { StreamsView } from '@/features/streams/StreamsView'
import { StreamView } from '@/features/streams/StreamView'
import { t } from '@/i18n/fr'
import { useResolvedTheme } from '@/lib/prefs'
import { messageOf, queryClient } from '@/lib/query'
import { loadSchemas } from '@/lib/schemas'
import { syncLinks } from '@/lib/socket'
import { UiRoot } from '@/ui'
import { EnvColor, envProps } from '@/ui/env'
import { useTabActive } from './active'
import css from './app.module.css'
import { tabsOf, type Tab, type TabKind } from './layout'
import { Sidebar } from './Sidebar'
import { closeTabs, useTabs } from './tabs'
import { TabWorkspace } from './TabWorkspace'

function Screen({ kind, conn = '', name = '' }: Tab) {
	switch (kind) {
		case 'home': return <ConnectionsView />
		case 'connection': return <ConnectionView id={conn} />
		case 'send': return <SendView conn={conn} />
		case 'streams': return <StreamsView conn={conn} />
		case 'stream': return <StreamView conn={conn} name={name} />
		case 'follow': return <FollowView conn={conn} name={name} />
		case 'kv': return <BucketsView conn={conn} />
		case 'bucket': return <BucketView conn={conn} name={name} />
		case 'objects': return <StoresView conn={conn} />
		case 'store': return <StoreView conn={conn} name={name} />
		case 'journal': return <JournalView />
		case 'settings': return <SettingsView />
		case 'about': return <AboutView />
	}
}

/** Une erreur de rendu reste dans son onglet. */
class Boundary extends Component<{ children: ReactNode }, { error?: unknown }> {
	state: { error?: unknown } = {}
	static getDerivedStateFromError(error: unknown) { return { error } }
	render() {
		if (this.state.error === undefined) return this.props.children
		return (
			<div className={css.crash} role="alert">
				<h2>{t.app.crashed}</h2><p>{messageOf(this.state.error)}</p>
				<button type="button" onClick={() => this.setState({ error: undefined })}>{t.common.retry}</button>
			</div>
		)
	}
}

/** Type de données affiché par chaque écran, tel qu'il figure dans les clés de requête. */
const DATA: Partial<Record<TabKind, string>> = { streams: 'streams', stream: 'streams', kv: 'kv', bucket: 'kv', objects: 'objects', store: 'objects' }

function TabContent({ tab }: { tab: Tab }) {
	const active = useTabActive()
	const color = useConnection(tab.conn)?.color
	useEffect(() => {
		if (active && tab.conn && DATA[tab.kind]) void queryClient.refetchQueries({ queryKey: [tab.conn, DATA[tab.kind]], type: 'active', stale: true })
	}, [active, tab])
	return <div className={css.screen} {...envProps(color)}><EnvColor value={color}><Boundary><Screen {...tab} /></Boundary></EnvColor></div>
}
const renderContent = (tab: TabNode<Tab>) => <TabContent tab={tab.data} />
const renderEmpty = () => <ConnectionsView />

export function App() {
	const theme = useResolvedTheme()
	const { layout, expanded, active } = useTabs()
	const known = useQuery({ queryKey: ['connections'], queryFn: connections.list }).data

	const activeConn = tabsOf(layout).find(tab => tab.id === active)?.data.conn

	useEffect(() => { document.documentElement.dataset.theme = theme }, [theme])
	useEffect(() => { void loadSchemas() }, [])
	useEffect(() => {
		if (!known) return
		const ids = known.map(c => c.id)
		closeTabs(tab => !!tab.conn && !ids.includes(tab.conn))
		syncLinks(ids.filter(id => expanded.includes(id) || tabsOf(layout).some(tab => tab.data.conn === id)))
	}, [known, layout, expanded])

	return (
		<UiRoot color={known?.find(c => c.id === activeConn)?.color}>
			<div className={css.shell}>
				<Sidebar connections={known ?? []} />
				<main className={css.main}>
					<TabWorkspace renderContent={renderContent} empty={renderEmpty} />
				</main>
			</div>
		</UiRoot>
	)
}
