import { Banana, Database, FileBox, Home, KeyRound, Layers, Package, ScrollText, Send, Settings, SlidersHorizontal, Waypoints, type LucideIcon } from 'lucide-react'
import { t } from '@/i18n/fr'
import type { TabKind } from './layout'

export const KINDS: Record<TabKind, { icon: LucideIcon, label: string }> = {
	home: { icon: Home, label: t.app.connections },
	connection: { icon: SlidersHorizontal, label: t.connections.settings },
	send: { icon: Send, label: t.app.send },
	streams: { icon: Layers, label: t.app.streams },
	stream: { icon: Database, label: t.app.streams },
	follow: { icon: Waypoints, label: t.follow.title },
	kv: { icon: KeyRound, label: t.app.kv },
	bucket: { icon: KeyRound, label: t.app.kv },
	objects: { icon: Package, label: t.app.objects },
	store: { icon: FileBox, label: t.app.objects },
	journal: { icon: ScrollText, label: t.app.journal },
	settings: { icon: Settings, label: t.app.settings },
	about: { icon: Banana, label: t.app.about },
}
