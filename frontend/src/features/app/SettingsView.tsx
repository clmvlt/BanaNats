import { RefreshCw } from 'lucide-react'
import { AutoHeadersField } from '@/features/headers/AutoHeadersField'
import { t } from '@/i18n/fr'
import { usePrefs } from '@/lib/prefs'
import { loadSchemas, useSchemas } from '@/lib/schemas'
import { Button, css, cx, Field, Header, Select } from '@/ui'

const s = t.settings

export function SettingsView() {
	const { theme, pageSize } = usePrefs()
	const { proto, cddl, isLoading } = useSchemas()
	return (
		<div className={css.page}>
			<Header title={s.title} />
			<div className={cx(css.panelBody, css.prose)}>
				<section className={css.section}>
					<h3>{s.appearance}</h3>
					<Field label={s.theme}><Select value={theme} options={[['light', s.light], ['dark', s.dark], ['system', s.system]]} onChange={next => usePrefs.setState({ theme: next })} /></Field>
				</section>
				<section className={css.section}>
					<h3>{s.messages}</h3>
					<Field label={s.pageSize}><Select value={String(pageSize)} options={['50', '100', '250', '500'].map(n => [n, n] as const)} onChange={n => usePrefs.setState({ pageSize: Number(n) })} /></Field>
				</section>
				<section className={css.section}>
					<h3>{t.headers.auto}</h3>
					<p className={css.soft}>{t.headers.autoHelp}</p>
					<AutoHeadersField />
				</section>
				<section className={css.section}>
					<h3>{s.schemas}</h3>
					<p className={css.soft}>{s.schemasHelp}</p>
					<div className={css.inline}><Button icon={RefreshCw} busy={isLoading} onClick={() => void loadSchemas()}>{t.payload.reload}</Button><span>{s.loaded(proto.length, cddl.length)}</span></div>
				</section>
			</div>
		</div>
	)
}
