/** Géométrie de la banane qui s'épluche, dans le même repère de 64 × 64 que `Banana`. */
export type Point = readonly [x: number, y: number]

/** Clics rapprochés sur le logo : la peau s'ouvre au 4e, tombe au 10e. */
export const FIRST_PEEL = 4
export const LAST_PEEL = 10
export const peelAfter = (clicks: number) => Math.min(1, Math.max(0, clicks - FIRST_PEEL + 1) / (LAST_PEEL - FIRST_PEEL + 1))

/** Part de la banane découverte quand une peau est entièrement tirée. */
export const CUT = .72
const CURL = 2.75
/** Le pan retourné est raccourci : à sa vraie longueur, il traînerait hors du dessin. */
const FLAP = .5
const STEPS = 18
const INNER: Point[] = [[43, 13], [44, 29], [33, 41], [12, 43]]
const OUTER: Point[] = [[54, 13], [62, 44], [35, 62], [10, 53]]

export const mix = (a: Point, b: Point, k: number): Point => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
export const unit = (a: Point, b: Point): Point => {
	const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1
	return [(b[0] - a[0]) / length, (b[1] - a[1]) / length]
}
export const steps = (from: number, to: number) => Array.from({ length: STEPS + 1 }, (_, i) => from + (to - from) * i / STEPS)
export const toPath = (points: Point[]) => `M${points.map(p => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join('L')}Z`

function bezier([a, b, c, d]: Point[], t: number): Point {
	const ab = mix(a, b, t), bc = mix(b, c, t), cd = mix(c, d, t)
	return mix(mix(ab, bc, t), mix(bc, cd, t), t)
}

/** Point de la banane : `u` va du creux au dos, `t` de la queue au bout. */
export const at = (u: number, t: number) => mix(bezier(INNER, t), bezier(OUTER, t), u)

/** La chair, arrondie du côté de la queue. */
export const FLESH = (() => {
	const half = (t: number) => .44 * Math.sqrt(1 - Math.max(0, 1 - t / .12) ** 2)
	const ts = [0, .01, .03, .06, .09, ...steps(.12, .97)]
	return toPath([...ts.map(t => at(.5 - half(t), t)), ...ts.reverse().map(t => at(.5 + half(t), t))])
})()
export const FIBERS = [.36, .66].map(u => `M${steps(.12, .95).map(t => at(u, t).map(n => n.toFixed(2)).join(' ')).join('L')}`)

export interface Strip { skin: string, flap: string, stem?: string }

/** Ce qui tient encore d'une peau comprise entre `u0` et `u1`, une fois ouverte jusqu'à `cut`. */
export const skinPath = (u0: number, u1: number, cut: number) => toPath([...steps(cut, 1).map(t => at(u0, t)), ...steps(1, cut).map(t => at(u1, t))])

/** La peau `index` sur `count`, tirée de `peel` (0 à 1) : ce qui tient encore, et le pan retourné. */
export function strip(index: number, count: number, peel: number): Strip {
	const u0 = index / count, u1 = (index + 1) / count, u = (u0 + u1) / 2
	const cut = CUT * peel
	const skin = skinPath(u0, u1, cut)

	const side = u < .5 ? -1 : 1
	const across = unit(at(0, cut), at(1, cut))
	const down = unit(at(.5, cut), at(.5, cut + .02))
	const ends = [at(u0, cut), at(u1, cut)] as const
	const width = Math.hypot(ends[1][0] - ends[0][0], ends[1][1] - ends[0][1])
	const length = FLAP * steps(0, cut).reduce((sum, t, i, all) => {
		if (!i) return 0
		const a = at(u, all[i - 1]), b = at(u, t)
		return sum + Math.hypot(b[0] - a[0], b[1] - a[1])
	}, 0)

	// le pan part dans le prolongement de la banane, puis se courbe vers l'extérieur et retombe
	const open = CURL * Math.min(1, peel * 2.2)
	const heading = (k: number): Point => {
		const angle = open * Math.min(1, k * 1.7)
		const back = -Math.cos(angle), out = side * Math.sin(angle)
		return [down[0] * back + across[0] * out, down[1] * back + across[1] * out]
	}
	const breadth = (k: number): Point => {
		const angle = open * Math.min(1, k * 1.7)
		return [across[0] * Math.cos(angle) + side * down[0] * Math.sin(angle), across[1] * Math.cos(angle) + side * down[1] * Math.sin(angle)]
	}
	let center = mix(ends[0], ends[1], .5)
	const left: Point[] = [], right: Point[] = []
	const push = (k: number) => {
		const w = breadth(k), half = width / 2 * (1 - .45 * k)
		left.push([center[0] - w[0] * half, center[1] - w[1] * half])
		right.push([center[0] + w[0] * half, center[1] + w[1] * half])
	}
	for (const k of steps(0, 1)) {
		if (k) { const h = heading(k); center = [center[0] + h[0] * length / STEPS, center[1] + h[1] * length / STEPS] }
		push(k)
	}
	const flap = toPath([...left, ...right.reverse()])
	if (index !== count - 1) return { skin, flap }

	// la queue reste au bout de la dernière peau
	const h = heading(1), w = breadth(1), tip = center
	const corner = (along: number, wide: number): Point => [tip[0] + h[0] * along + w[0] * wide, tip[1] + h[1] * along + w[1] * wide]
	return { skin, flap, stem: toPath([corner(0, -2.2), corner(4, -2.4), corner(9.5, -3.4), corner(10, 2.8), corner(4, 2.4), corner(0, 2.2)]) }
}
