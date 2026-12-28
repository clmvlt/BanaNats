import { useQuery } from '@tanstack/react-query'
import { app } from '@/api'
import { Logo } from '@/brand/Logo'
import { t } from '@/i18n/fr'
import { openExternal } from '@/lib/external'
import { Button, css, cx, Header } from '@/ui'

const a = t.about

export function AboutView() {
	const { data } = useQuery({ queryKey: ['about'], queryFn: app.about, staleTime: 3600_000 })
	return (
		<div className={css.page}>
			<Header title={a.title} />
			<div className={cx(css.panelBody, css.prose)}>
				<Logo large />
				<p>{a.wink}</p>
				<p><strong>{a.version} {data?.current_version || a.dev}</strong></p>
				{data && <p>{data.should_update ? a.update(data.latest_version) : data.latest_version ? a.latest : a.unknown}</p>}
				{data?.should_update && <div><Button variant="primary" onClick={() => openExternal('https://github.com/clmvlt/BanaNats/releases')}>{a.download}</Button></div>}
				<p className={css.soft}>{a.disclaimer}</p>
			</div>
		</div>
	)
}
