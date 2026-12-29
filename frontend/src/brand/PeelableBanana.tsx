import { useEffect, useRef, useState, type ReactNode } from 'react'
import { FIBERS, FLESH, strip } from './peel'

export const calm = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches

/** Rejoint les valeurs voulues en douceur, image par image. */
export function useGlide(target: number[]): number[] {
	const [shown, setShown] = useState(target)
	const current = useRef(shown)
	const key = target.join()
	useEffect(() => {
		const goal = key.split(',').map(Number)
		let frame = 0, last = performance.now()
		const step = (now: number) => {
			const k = calm() ? 1 : 1 - Math.exp(-(now - last) / 70)
			last = now
			const next = goal.map((g, i) => Math.abs(g - current.current[i]) < .002 ? g : current.current[i] + (g - current.current[i]) * k)
			current.current = next
			setShown(next)
			if (next.some((v, i) => v !== goal[i])) frame = requestAnimationFrame(step)
		}
		frame = requestAnimationFrame(step)
		return () => cancelAnimationFrame(frame)
	}, [key])
	return shown
}

/** Le corps de la banane : la chair dessous, `children` (les peaux), puis le bout noir. */
export function BananaBody({ stroke, children }: { stroke: number, children: ReactNode }) {
	return (
		<g stroke="#2b2110" strokeWidth={stroke} strokeLinejoin="round" strokeLinecap="round">
			<path d={FLESH} fill="#fff3c4" />
			{FIBERS.map(d => <path key={d} d={d} fill="none" stroke="#e8d28c" strokeWidth={stroke * .6} />)}
			{children}
			<path d="M12 43C5 44 4 51 10 53L13 53Q11 48 14 43Z" fill="#2b2110" pointerEvents="none" />
		</g>
	)
}

/** La petite banane du logo, ouverte. Une valeur de 0 à 1 par peau, du creux vers le dos. */
export function PeelableBanana({ peels, stroke }: { peels: number[], stroke: number }) {
	return (
		<BananaBody stroke={stroke}>
			{peels.map((peel, index) => {
				const s = strip(index, peels.length, peel)
				return (
					<g key={index}>
						<path d={s.skin} fill={index === peels.length - 1 ? '#f5bf14' : '#ffd42a'} />
						{peel > 0 && <path d={s.flap} fill="#ffe88a" />}
						{s.stem && <path d={s.stem} fill="#7d5700" />}
					</g>
				)
			})}
		</BananaBody>
	)
}
