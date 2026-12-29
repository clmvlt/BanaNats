import { expect, it } from 'vitest'
import type { Point } from './peel'
import { SoftPeel } from './softPeel'

const run = (peel: SoftPeel, seconds: number) => { for (let i = 0; i < seconds * 120; i++) peel.step() }
const peels = () => [0, 1, 2].map(i => new SoftPeel(i, 3))
/** Le long de la banane, de la queue vers le bout. */
const DOWN: Point = [-.73, .68]
const pull = (peel: SoftPeel, distance: number) => { const [x, y] = peel.tip; peel.held = [x + DOWN[0] * distance, y + DOWN[1] * distance] }

it('reste entrouverte tant que personne ne tire', () => {
	for (const p of peels()) { run(p, 3); expect(p.progress).toBeLessThan(.2) }
})

it('ne cède pas quand on tire vers le haut', () => {
	for (const p of peels()) { pull(p, -30); run(p, 2); expect(p.progress).toBeLessThan(.2) }
})

it('se déchire en tirant vers le bas, et reste là une fois lâchée', () => {
	for (const p of peels()) {
		pull(p, 28)
		run(p, 1.5)
		const { progress } = p
		expect(progress).toBeGreaterThan(.25)
		expect(progress).toBeLessThan(1)
		p.held = undefined
		run(p, 2)
		expect(p.progress).toBe(progress)
	}
})

it('suit la main une fois tendue', () => {
	for (const p of peels()) {
		pull(p, 28)
		run(p, 2)
		expect(Math.hypot(p.tip[0] - p.held![0], p.tip[1] - p.held![1])).toBeLessThan(4)
	}
})

it("tombe jusqu'au bout puis se calme", () => {
	for (const p of peels()) {
		p.open(1)
		run(p, 4)
		expect(p.done).toBe(true)
		const [x, y] = p.tip
		run(p, .5)
		expect(Math.hypot(p.tip[0] - x, p.tip[1] - y)).toBeLessThan(.1)
		expect(JSON.stringify(p.shape())).not.toMatch(/NaN|Infinity/)
	}
})
