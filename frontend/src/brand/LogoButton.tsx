import { useEffect, useRef, useState } from 'react'
import { t } from '@/i18n/fr'
import { Banana } from './Banana'
import { BananaParty } from './BananaParty'
import css from './brand.module.css'
import { LAST_PEEL, peelAfter } from './peel'
import { calm, PeelableBanana, useGlide } from './PeelableBanana'

/** Sans nouveau clic pendant ce temps, la banane se referme. */
const FORGET = 2500
const BEFORE_PARTY = 650

/** Le logo ramène à l'accueil. En insistant, on épluche sa banane. */
export function LogoButton({ className, onClick }: { className?: string, onClick: () => void }) {
	const [clicks, setClicks] = useState(0)
	const [party, setParty] = useState(false)
	const banana = useRef<HTMLSpanElement>(null)
	const peel = peelAfter(clicks)
	const shown = useGlide([peel, peel])

	useEffect(() => {
		if (!clicks) return
		const timer = setTimeout(() => {
			setClicks(0)
			if (clicks >= LAST_PEEL) setParty(true)
		}, clicks >= LAST_PEEL ? BEFORE_PARTY : FORGET)
		return () => clearTimeout(timer)
	}, [clicks])

	const click = () => {
		onClick()
		if (clicks >= LAST_PEEL) return
		setClicks(clicks + 1)
		if (calm()) return
		const angle = (clicks % 2 ? -1 : 1) * (14 + clicks * 2)
		banana.current?.getAnimations().forEach(a => a.cancel())
		banana.current?.animate([
			{ transform: 'none' },
			{ transform: `translateY(-3px) rotate(${angle}deg) scale(1.15)` },
			{ transform: `rotate(${-angle * .6}deg)` },
			{ transform: `rotate(${angle * .3}deg)` },
			{ transform: 'none' },
		], { duration: 420, easing: 'ease-out' })
	}

	return (
		<>
			<button type="button" className={className} aria-label={`${t.app.name}, ${t.app.home}`} onClick={click}>
				<span className={css.logo}>
					<span ref={banana} className={css.wobble}>
						{shown.some(p => p > 0)
							? <svg width={30} height={30} viewBox="0 0 64 64" aria-hidden="true"><PeelableBanana peels={shown} stroke={2.4} /></svg>
							: <Banana size={30} />}
					</span>
					<span>BANA<b>NATS</b></span>
				</span>
			</button>
			<BananaParty open={party} onClose={() => setParty(false)} />
		</>
	)
}
