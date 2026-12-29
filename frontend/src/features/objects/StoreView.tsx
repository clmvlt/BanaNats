import { useQuery } from '@tanstack/react-query'
import { Trash2 } from 'lucide-react'
import { objects as api } from '@/api'
import type { Config } from '@/api/types'
import { ConfigForm } from '@/features/config/ConfigForm'
import { storeSections } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { Button, css, Header, Loaded, Tabs } from '@/ui'
import { FilesPanel } from './FilesPanel'
import { useDeleteStore } from './useDeleteStore'

export function StoreView({ conn, name }: { conn: string, name: string }) {
	const query = useQuery({ queryKey: [conn, 'objects', name], queryFn: () => api.get(conn, name) })
	// même requête que FilesPanel
	const files = useQuery({ queryKey: [conn, 'objects', name, 'files'], queryFn: () => api.files(conn, name) })
	const remove = useDeleteStore(conn)
	const update = useAction((c: Config) => api.update(conn, name, c), { done: t.kv.updated(name), failed: t.kv.updateFailed, refresh: [[conn, 'objects']] })
	return (
		<div className={css.page}>
			<Loaded query={query}>{store => (
				<>
					<Header title={name}><Button variant="danger" icon={Trash2} onClick={() => void remove(name)}>{t.kv.remove}</Button></Header>
					<Tabs tabs={[
						{ id: 'files', label: t.objects.files, count: files.data?.length, content: <FilesPanel conn={conn} bucket={name} /> },
						{ id: 'config', label: t.common.config, content: <ConfigForm key={JSON.stringify(store.config)} title={t.common.config} sections={storeSections} initial={store.config ?? { bucket: name, description: store.description }} editing required="bucket" busy={update.isPending} onSave={c => update.mutate(c)} /> },
					]} />
				</>
			)}</Loaded>
		</div>
	)
}
