import { useQuery } from '@tanstack/react-query'
import { Trash2 } from 'lucide-react'
import { kv as api } from '@/api'
import type { Bucket, Config } from '@/api/types'
import { ConfigForm } from '@/features/config/ConfigForm'
import { bucketSections } from '@/features/config/sections'
import { t } from '@/i18n/fr'
import { useAction } from '@/lib/query'
import { Button, css, Header, Loaded, Tabs } from '@/ui'
import { KeysPanel } from './KeysPanel'
import { useDeleteBucket } from './useDeleteBucket'

/** Sans configuration complète, on retient ce que l'état du bucket en dit. */
const configOf = (b: Bucket): Config => b.config ?? { bucket: b.bucket, history: b.history, ttl: b.ttl, compression: b.compressed }

export function BucketView({ conn, name }: { conn: string, name: string }) {
	const query = useQuery({ queryKey: [conn, 'kv', name], queryFn: () => api.get(conn, name) })
	// même requête que KeysPanel ; `bucket.values` compterait aussi les anciennes versions
	const keys = useQuery({ queryKey: [conn, 'kv', name, 'keys'], queryFn: () => api.keys(conn, name) })
	const remove = useDeleteBucket(conn)
	const update = useAction((c: Config) => api.update(conn, name, c), { done: t.kv.updated(name), failed: t.kv.updateFailed, refresh: [[conn, 'kv']] })
	return (
		<div className={css.page}>
			<Loaded query={query}>{bucket => (
				<>
					<Header title={name}><Button variant="danger" icon={Trash2} onClick={() => void remove(name)}>{t.kv.remove}</Button></Header>
					<Tabs tabs={[
						{ id: 'keys', label: t.kv.keys, count: keys.data?.filter(k => !k.is_deleted).length, content: <KeysPanel conn={conn} bucket={name} allowTtl={!!bucket.config?.limit_marker_ttl} /> },
						{ id: 'config', label: t.common.config, content: <ConfigForm key={JSON.stringify(bucket.config)} title={t.common.config} sections={bucketSections} initial={configOf(bucket)} editing required="bucket" busy={update.isPending} onSave={c => update.mutate(c)} /> },
					]} />
				</>
			)}</Loaded>
		</div>
	)
}
