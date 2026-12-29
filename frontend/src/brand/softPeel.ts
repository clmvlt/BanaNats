import { at, mix, skinPath, toPath, unit, type Point } from './peel'

/**
 * Peaux du plein écran. Chacune est un ruban accroché là où la peau tient encore : il part vers le haut
 * puis s'incline d'un angle `bend` en s'éloignant de la banane. Un ressort anime cet angle, et le bout
 * suit avec un léger retard. La courbe ne tourne que dans un sens : elle ne peut ni boucler ni se plier.
 */

/** Inclinaison de la banane à l'écran, en degrés. Le poids en tient compte. */
export const TILT = -44
export const PEEL_STEP = 1 / 120
/** Vers le bas de l'écran, dans le repère de la banane. */
const FLOOR: Point = [Math.sin(TILT * Math.PI / 180), Math.cos(TILT * Math.PI / 180)]
const OPENED = .64
const AJAR = .07
const AJAR_BEND = .55
const LINKS = 16
/** Le pan est un peu plus court que la peau retirée, pour rester dans l'écran. */
const SHRINK = .66
/** Part de sa longueur que le ruban atteint une fois tendu, à cause de la courbe du départ. */
const REACH = .9
/** Vitesses de déchirure, en part de banane par seconde. */
const TEAR = 2.2
const FALL = 1
/** Au repos, la peau reste de son côté ; à la main, elle peut passer devant la banane. */
const MAX_REST = 2.95
const MAX_BEND = 5.2

const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n))
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1]

/** Longueur de banane entre la queue et chaque centième. */
const LENGTHS = Array.from({ length: 100 }, (_, i) => i / 100).reduce((all, t) => {
	const a = at(.5, t), b = at(.5, t + .01)
	return [...all, all[all.length - 1] + Math.hypot(b[0] - a[0], b[1] - a[1])]
}, [0])
function flapLength(cut: number) {
	const i = Math.floor(cut * 100)
	return SHRINK * (LENGTHS[i] + (LENGTHS[i + 1] - LENGTHS[i]) * (cut * 100 - i))
}

const ribbon = (left: Point[], right: Point[]) => toPath([...left, ...[...right].reverse()])

export interface FlapShape { skin: string, outside?: string, inside?: string, stem?: string }

export class SoftPeel {
	/** Bout de la banane découvert, et jusqu'où la peau continue de tomber seule. */
	private cut = AJAR
	private goal = AJAR
	/** Là où la main tire, dans le repère de la banane. */
	held?: Point
	readonly front: boolean
	private readonly side: number
	private readonly u0: number
	private readonly u1: number
	private readonly last: boolean
	private bend = AJAR_BEND
	private speed = 0
	/** Retard du bout sur le reste du ruban. */
	private lag = 0
	/** Écart latéral de la peau de devant, qui suit la main. */
	private lean = 0
	/** Longueur du virage au départ : court quand on tire, ample quand la peau pend. */
	private curve = .34

	constructor(index: number, count: number) {
		this.u0 = index / count
		this.u1 = (index + 1) / count
		this.last = index === count - 1
		const u = (this.u0 + this.u1) / 2
		this.front = Math.abs(u - .5) < .01
		this.side = u < .5 ? -1 : 1
	}

	get done() { return this.cut >= OPENED }
	/** De 0 à 1. */
	get progress() { return this.cut / OPENED }

	open(progress: number) { this.goal = clamp(progress * OPENED, this.goal, OPENED) }

	/** Soulève la peau, qui retombe ensuite. */
	lift(speed: number) { this.speed -= speed }

	private root() {
		const down = unit(at(.5, this.cut - .01), at(.5, this.cut + .01))
		const across: Point = [down[1], -down[0]]
		return { base: at((this.u0 + this.u1) / 2, this.cut), down, across }
	}

	step() {
		const dt = PEEL_STEP
		const { base, down, across } = this.root()
		let rest: number, stiffness: number, damping: number, lean = 0
		if (this.held) {
			const d: Point = [this.held[0] - base[0], this.held[1] - base[1]]
			const up = -dot(d, down), out = dot(d, across)
			const distance = Math.hypot(up, out)
			// la peau ne cède que tirée vers le côté ou vers le bas, jamais vers le haut
			const angle = Math.atan2(Math.abs(out), up)
			const strain = distance - flapLength(this.cut) * REACH
			if (strain > 0) this.cut = Math.min(OPENED, this.cut + TEAR * dt * Math.min(1, strain / 6) * clamp((angle - .9) / .5, 0, 1))
			// le virage du départ dévie le bout : on vise d'après l'endroit où il se trouve vraiment
			const tip = this.tip, reached: Point = [tip[0] - base[0], tip[1] - base[1]]
			const tipUp = -dot(reached, down), tipOut = dot(reached, across) * this.side
			if (this.front) {
				rest = this.bend + (tipUp - up) / flapLength(this.cut)
				lean = clamp(out, -distance * .95, distance * .95)
			} else {
				// angles comptés vers l'extérieur, sans saut quand la main passe devant la banane
				const turn = (o: number, u: number) => { const a = Math.atan2(o, u); return a < -1.2 ? a + 2 * Math.PI : a }
				rest = this.bend + turn(out * this.side, up) - turn(tipOut, tipUp)
			}
			stiffness = 500
			damping = 40
		} else {
			// une peau courte se tient presque droite ; plus longue, elle pend
			const { progress } = this
			const loose = clamp((progress - .1) / .35, 0, 1)
			const cross = dot(FLOOR, across) * this.side, along = -dot(FLOOR, down)
			let hang = this.front ? 2.8 : Math.atan2(cross, along)
			if (hang < 0) hang = MAX_REST
			rest = AJAR_BEND + (Math.min(hang, MAX_REST) - AJAR_BEND) * loose * loose * (3 - 2 * loose)
			stiffness = 95
			damping = 6.5
		}
		this.goal = Math.max(this.goal, this.cut)
		this.cut = Math.min(this.goal, this.cut + FALL * dt)

		rest = clamp(rest, 0, this.front ? MAX_REST : MAX_BEND)
		this.speed += ((rest - this.bend) * stiffness - this.speed * damping) * dt
		this.bend += this.speed * dt
		if (this.bend < 0 || this.bend > MAX_BEND) {
			// contre la banane, elle rebondit à peine
			this.bend = clamp(this.bend, 0, MAX_BEND)
			this.speed *= -.2
		}
		this.lag += (clamp(-this.speed * .09, -.7, .7) - this.lag) * Math.min(1, dt * 14)
		this.lean += (lean - this.lean) * Math.min(1, dt * 12)
		this.curve += ((this.held ? .16 : .34) - this.curve) * Math.min(1, dt * 9)
	}

	/** Le milieu du ruban, de la peau vers le bout, avec sa direction. */
	private spine() {
		const { base, down, across } = this.root()
		const link = flapLength(this.cut) / LINKS
		let point = base
		return Array.from({ length: LINKS + 1 }, (_, k) => {
			const s = k / LINKS
			const angle = clamp(this.bend * (1 - Math.exp(-s / this.curve)) / (1 - Math.exp(-1 / this.curve)) + this.lag * s * s, 0, this.front ? Math.PI : 5.4)
			const up = Math.cos(angle), out = this.front ? 0 : Math.sin(angle) * this.side
			const heading: Point = [-down[0] * up + across[0] * out, -down[1] * up + across[1] * out]
			if (k) point = [point[0] + heading[0] * link, point[1] + heading[1] * link]
			const lean = this.front ? this.lean * s * s : 0
			return { s, heading, height: -dot(point, down), point: [point[0] + across[0] * lean, point[1] + across[1] * lean] as Point }
		})
	}

	get tip() { return this.spine()[LINKS].point }

	shape(): FlapShape {
		const { cut, u0, u1 } = this
		const { across } = this.root()
		const spine = this.spine()
		const ends = [at(u0, cut), at(u1, cut)] as const
		const width = Math.hypot(ends[1][0] - ends[0][0], ends[1][1] - ends[0][1])
		const skin = skinPath(u0, u1, cut)
		const left: Point[] = [], right: Point[] = []
		spine.forEach(({ s, heading, point }, k) => {
			const w: Point = this.front ? across : [-heading[1], heading[0]]
			const half = width / 2 * (1 - .5 * s ** 1.6)
			left.push(k ? [point[0] - w[0] * half, point[1] - w[1] * half] : ends[0])
			right.push(k ? [point[0] + w[0] * half, point[1] + w[1] * half] : ends[1])
		})

		if (this.front) {
			// vue de face : le dehors tant que la peau monte, puis le dedans quand elle retombe vers nous
			const top = spine.reduce((best, n, k) => n.height > spine[best].height ? k : best, 0)
			return {
				skin,
				outside: top > 0 ? ribbon(left.slice(0, top + 1), right.slice(0, top + 1)) : undefined,
				inside: top < LINKS ? ribbon(left.slice(top), right.slice(top)) : undefined,
			}
		}
		// de profil, on voit le dedans et une tranche de peau du côté de la banane
		const outer = this.side < 0 ? left : right, inner = this.side < 0 ? right : left
		const shape: FlapShape = { skin, outside: ribbon(left, right), inside: ribbon(inner, inner.map((p, i) => mix(p, outer[i], .72))) }
		if (this.last) {
			const { point, heading: h } = spine[LINKS], w: Point = [-h[1], h[0]]
			const corner = (along: number, wide: number): Point => [point[0] + h[0] * along + w[0] * wide, point[1] + h[1] * along + w[1] * wide]
			shape.stem = toPath([corner(-.6, -2.3), corner(4, -2.3), corner(9, -3.2), corner(9.6, 2.8), corner(4, 2.2), corner(-.6, 2.3)])
		}
		return shape
	}
}
