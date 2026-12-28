import { ChevronDown, ChevronRight, Monitor, Moon, SlidersHorizontal, Sun } from 'lucide-react'
import type { Connection } from '@/api/types'
import { Logo } from '@/brand/Logo'
import { t } from '@/i18n/fr'
import { usePrefs, type Theme } from '@/lib/prefs'
import { useSessions } from '@/lib/socket'
import { cx, Tip } from '@/ui'
import css from './app.module.css'
import { KINDS } from './kinds'
import { tabsOf, type TabKind } from './layout'
import { openTab, toggleExpanded, useTabs } from './tabs'

const SECTIONS: TabKind[] = ['send', 'streams', 'kv', 'objects']
const PAGES: TabKind[] = ['journal', 'settings', 'about']
const NEXT_THEME: Record<Theme, Theme> = { light: 'dark', dark: 'system', system: 'light' }
const THEME_ICON = { light: Sun, dark: Moon, system: Monitor }
/** Une ressource ouverte garde sa rubrique en surbrillance. */
const PARENT: Partial<Record<TabKind, TabKind>> = { stream: 'streams', bucket: 'kv', store: 'objects' }

function NavItem({ kind, conn, current }: { kind: TabKind, conn?: string, current: boolean }) {
	const { icon: Icon, label } = KINDS[kind]
	return (
		<button type="button" className={cx(css.nav, conn && css.sub, current && css.current)} aria-current={current ? 'page' : undefined} onClick={() => openTab(kind, conn)}>
			<Icon size={16} />{label}
		</button>
	)
}

function ConnectionItem({ connection, active }: { connection: Connection, active?: { kind: TabKind, conn?: string } }) {
	const open = useTabs(s => s.expanded.includes(connection.id))
	const session = useSessions(s => s[connection.id])
	const current = active?.conn === connection.id ? PARENT[active.kind] ?? active.kind : undefined
	const status = session && t.status[session.status] + (session.error ? ` : ${session.error}` : '')
	const Chevron = open ? ChevronDown : ChevronRight
	return (
		<li>
			<div className={css.connection}>
				<button type="button" className={css.nav} aria-expanded={open} title={connection.hosts?.join(', ')} onClick={() => toggleExpanded(connection.id)}>
					<Chevron size={16} />
					<span className={css.connectionName}>{connection.name}</span>
					{status && <span className={css.dot} data-status={session.status} role="img" aria-label={status} title={status} />}
				</button>
				<Tip text={t.connections.settings}>
					<button type="button" className={cx(css.gear, current === 'connection' && css.current)} aria-label={`${t.connections.settings} : ${connection.name}`} onClick={() => openTab('connection', connection.id)}>
						<SlidersHorizontal size={15} />
					</button>
				</Tip>
			</div>
			{open && SECTIONS.map(kind => <NavItem key={kind} kind={kind} conn={connection.id} current={current === kind} />)}
		</li>
	)
}

export function Sidebar({ connections }: { connections: Connection[] }) {
	const active = useTabs(s => tabsOf(s.layout).find(tab => tab.id === s.active))?.data
	const theme = usePrefs(s => s.theme)
	const ThemeIcon = THEME_ICON[theme]
	return (
		<nav className={css.sidebar} aria-label={t.app.navigation}>
			<button type="button" className={css.brand} aria-label={`${t.app.name}, ${t.app.home}`} onClick={() => openTab('home')}><Logo /></button>
			<NavItem kind="home" current={!active || active.kind === 'home'} />
			<ul className={css.connections}>
				{connections.map(c => <ConnectionItem key={c.id} connection={c} active={active} />)}
			</ul>
			{PAGES.map(kind => <NavItem key={kind} kind={kind} current={active?.kind === kind} />)}
			<button type="button" className={css.nav} onClick={() => usePrefs.setState({ theme: NEXT_THEME[theme] })}><ThemeIcon size={16} />{t.app.theme[theme]}</button>
		</nav>
	)
}
