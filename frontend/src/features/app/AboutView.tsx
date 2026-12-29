import { app } from '@/api'
import { Logo } from '@/brand/Logo'
import { t } from '@/i18n/fr'
import { openExternal } from '@/lib/external'
import { useAction } from '@/lib/query'
import { Button, css, cx, Header } from '@/ui'
import { useAbout } from './useAbout'

const a = t.about

export function AboutView() {
	const { data } = useAbout()
	const install = useAction(app.update, { done: a.restarting, failed: a.installFailed })
	const installing = install.isPending || install.isSuccess
	return (
		<div className={css.page}>
			<Header title={a.title} />
			<div className={cx(css.panelBody, css.prose)}>
				<Logo large />
				<p>{a.credits}</p>
				<p><strong>{a.version} {data?.current_version || a.dev}</strong></p>
				{data && <p>{data.should_update ? a.update(data.latest_version) : data.latest_version ? a.latest : a.unknown}</p>}
				{data?.should_update && (
					<div className={css.inline}>
						{data.can_install && <Button variant="primary" busy={installing} onClick={() => install.mutate()}>{installing ? a.installing : a.install}</Button>}
						<Button variant={data.can_install ? undefined : 'primary'} onClick={() => openExternal('https://github.com/clmvlt/BanaNats/releases')}>{a.download}</Button>
					</div>
				)}
			</div>
		</div>
	)
}
