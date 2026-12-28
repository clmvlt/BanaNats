import { Banana } from './Banana'
import css from './brand.module.css'

export function Logo({ large }: { large?: boolean }) {
	return (
		<span className={large ? `${css.logo} ${css.large}` : css.logo} role="img" aria-label="BanaNats">
			<Banana size={large ? 72 : 30} /><span>BANA<b>NATS</b></span>
		</span>
	)
}
