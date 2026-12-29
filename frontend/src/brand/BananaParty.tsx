import { Dialog } from 'radix-ui'
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { t } from '@/i18n/fr'
import css from './brand.module.css'
import type { Point } from './peel'
import { BananaBody, calm } from './PeelableBanana'
import { PEEL_STEP, SoftPeel, TILT } from './softPeel'

const COUNT = 3
/** Au-delà, une peau lâchée finit de tomber seule. */
const FALLS = .55
/** Avancée d'une peau à chaque clic, ou à la touche Entrée. */
const NUDGE = .34
/** Distance avant qu'un clic devienne un geste, dans le repère de la banane. */
const THRESHOLD = .8
const BEFORE_CLOSE = 1700

/** Plein écran : il faut éplucher la banane pour retrouver l'application (Échap marche aussi). */
export function BananaParty({ open, onClose }: { open: boolean, onClose: () => void }) {
	return (
		<Dialog.Root open={open} onOpenChange={o => { if (!o) onClose() }}>
			<Dialog.Portal>
				<Dialog.Content className={css.party} aria-describedby={undefined} onOpenAutoFocus={e => { e.preventDefault(); (e.currentTarget as HTMLElement).focus() }}>
					<Peeling onDone={onClose} />
				</Dialog.Content>
			</Dialog.Portal>
		</Dialog.Root>
	)
}

function Peeling({ onDone }: { onDone: () => void }) {
	const [peels] = useState(() => Array.from({ length: COUNT }, (_, i) => new SoftPeel(i, COUNT)))
	const [, draw] = useState(0)
	const [left, setLeft] = useState(COUNT)
	const banana = useRef<SVGSVGElement>(null)
	const space = useRef<SVGGElement>(null)
	const drag = useRef<{ peel: SoftPeel, from: Point, moved: boolean }>(undefined)
	const done = left === 0

	const close = useRef(onDone)
	useEffect(() => { close.current = onDone })
	useEffect(() => {
		if (!done) return
		// le saut de joie fait voler les peaux
		const jump = setTimeout(() => peels.forEach(p => p.lift(7)), 350)
		const timer = setTimeout(() => close.current(), BEFORE_CLOSE)
		return () => { clearTimeout(jump); clearTimeout(timer) }
	}, [done, peels])

	useEffect(() => {
		let frame = 0, last = performance.now(), late = 0, open = COUNT
		const loop = (now: number) => {
			// après un arrêt, on reprend sans rattraper tout le temps perdu ; sans animations, on va droit au repos
			late = calm() ? 2 : late + Math.min(.05, (now - last) / 1000)
			last = now
			for (; late >= PEEL_STEP; late -= PEEL_STEP) for (const p of peels) p.step()
			const remaining = peels.filter(p => !p.done).length
			if (remaining !== open) {
				open = remaining
				setLeft(remaining)
				if (remaining && !calm()) banana.current?.animate([{ scale: '1' }, { scale: '1.05 .95' }, { scale: '.98 1.03' }, { scale: '1' }], { duration: 320, easing: 'ease-out' })
			}
			draw(n => n + 1)
			frame = requestAnimationFrame(loop)
		}
		frame = requestAnimationFrame(loop)
		return () => cancelAnimationFrame(frame)
	}, [peels])

	const nudge = (peel: SoftPeel) => peel.open(peel.progress + NUDGE > .9 ? 1 : peel.progress + NUDGE)
	const position = (e: PointerEvent): Point => {
		const matrix = space.current?.getScreenCTM()
		if (!matrix) return [0, 0]
		const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse())
		return [p.x, p.y]
	}
	const move = (e: PointerEvent) => {
		const d = drag.current
		if (!d) return
		// bouton relâché hors de la fenêtre
		if (!e.buttons) { release(e); return }
		const p = position(e)
		if (Math.hypot(p[0] - d.from[0], p[1] - d.from[1]) > THRESHOLD) d.moved = true
		if (d.moved) d.peel.held = p
	}
	const release = (e: PointerEvent) => {
		const d = drag.current
		drag.current = undefined
		if (!d) return
		d.peel.held = undefined
		if (!d.moved) { if (e.type === 'pointerup') nudge(d.peel) }
		else if (d.peel.progress > FALLS) d.peel.open(1)
	}

	// les pans de côté passent derrière celui de devant
	const shapes = peels.map((peel, index) => ({ peel, index, ...peel.shape() })).sort((a, b) => Number(a.peel.front) - Number(b.peel.front))
	const skin = (index: number) => index === COUNT - 1 ? '#f5bf14' : '#ffd42a'
	return (
		<>
			<div className={css.rays} />
			<Dialog.Title className={css.partyTitle}>BANA<b>NATS</b></Dialog.Title>
			<svg ref={banana} className={css.bigBanana} data-done={done || undefined} viewBox="-6 -4 76 81" onPointerMove={move} onPointerUp={release} onPointerCancel={release} onLostPointerCapture={release}>
				<g ref={space} transform={`rotate(${TILT} 32 32)`}>
					<BananaBody stroke={1.1}>
						{shapes.map(s => <path key={s.index} d={s.skin} fill={skin(s.index)} pointerEvents="none" />)}
						{shapes.map(s => (
							<g key={s.index} {...!s.peel.done && {
								className: css.strip, role: 'button', tabIndex: 0, 'aria-label': t.party.strip(s.index + 1, COUNT),
								onPointerDown: (e: PointerEvent<SVGGElement>) => {
									if (e.button !== 0) return
									e.currentTarget.ownerSVGElement?.setPointerCapture(e.pointerId)
									drag.current = { peel: s.peel, from: position(e), moved: false }
								},
								onKeyDown: (e: KeyboardEvent) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); nudge(s.peel) } },
							}}>
								{/* toute la peau s'attrape, pas seulement le pan */}
								<path d={s.skin} fill="transparent" stroke="none" />
								{s.outside && <path d={s.outside} fill={skin(s.index)} className={css.outline} />}
								{s.inside && <path d={s.inside} fill="#ffefa8" stroke={s.peel.front ? undefined : 'none'} />}
								{s.outside && !s.peel.front && <path d={s.outside} fill="none" />}
								{s.stem && <path d={s.stem} fill="#7d5700" />}
							</g>
						))}
					</BananaBody>
				</g>
			</svg>
			<p className={css.partyHint} role="status">{done ? t.party.done : t.party.hint}</p>
		</>
	)
}
