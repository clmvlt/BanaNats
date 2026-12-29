import { t } from '@/i18n/fr'
import { queryClient } from '@/lib/query'
import { css, Header } from '@/ui'
import { PublishForm } from './PublishForm'

export function SendView({ conn }: { conn: string }) {
	return (
		<div className={css.page}>
			<Header title={t.publish.title} />
			{/* le message a pu rejoindre un stream affiché ailleurs */}
			<PublishForm conn={conn} onSent={() => void queryClient.invalidateQueries({ queryKey: [conn, 'streams'] })} />
		</div>
	)
}
