import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from 'react'

/** Distance à parcourir avant qu'un clic devienne un déplacement. */
const THRESHOLD = 5

/** Range une liste à la souris, ou avec Alt et les flèches. Chaque élément porte `data-order-id`. */
export function useDragOrder(ids: string[], move: (id: string, index: number) => void) {
	const [drag, setDrag] = useState<{ id: string, index: number } | null>(null)
	const dragged = useRef(false)
	const stop = useRef<(() => void) | null>(null)
	const latestMove = useRef(move)
	useEffect(() => { latestMove.current = move })
	useEffect(() => () => stop.current?.(), [])

	/** Suit la souris sur toute la fenêtre : un geste rapide quitte le bouton dès son premier mouvement. */
	const start = (id: string, e: ReactPointerEvent<HTMLElement>) => {
		dragged.current = false
		if (e.button !== 0) return
		stop.current?.()
		const list = e.currentTarget.closest('ul')
		const from = e.clientY
		let index: number | null = null
		const onMove = (event: PointerEvent) => {
			if (index === null && Math.abs(event.clientY - from) < THRESHOLD) return
			dragged.current = true
			index = [...list?.querySelectorAll<HTMLElement>('[data-order-id]') ?? []].filter(item => {
				const { top, height } = item.getBoundingClientRect()
				return item.dataset.orderId !== id && top + height / 2 < event.clientY
			}).length
			setDrag({ id, index })
		}
		const onUp = () => {
			if (index !== null) latestMove.current(id, index)
			end()
		}
		const onKey = (event: globalThis.KeyboardEvent) => { if (event.key === 'Escape') end() }
		const end = () => {
			window.removeEventListener('pointermove', onMove)
			window.removeEventListener('pointerup', onUp)
			window.removeEventListener('pointercancel', end)
			window.removeEventListener('keydown', onKey)
			stop.current = null
			setDrag(null)
		}
		window.addEventListener('pointermove', onMove)
		window.addEventListener('pointerup', onUp)
		window.addEventListener('pointercancel', end)
		window.addEventListener('keydown', onKey)
		stop.current = end
	}

	const others = drag ? ids.filter(id => id !== drag.id) : []
	return {
		dragging: drag?.id,
		/** Trait d'insertion à dessiner sur cet élément. */
		dropAt: (id: string) => !drag || drag.index === ids.indexOf(drag.id) ? undefined
			: others[drag.index] === id ? 'before' as const
				: drag.index === others.length && others.at(-1) === id ? 'after' as const : undefined,
		handle: (id: string) => ({
			onPointerDown: (e: ReactPointerEvent<HTMLElement>) => start(id, e),
			// le clic qui suit un déplacement ne déplie pas la connexion ; `detail` vaut 0 au clavier
			onClickCapture: (e: { detail: number, stopPropagation: () => void }) => { if (dragged.current && e.detail) e.stopPropagation() },
			onKeyDown: (e: KeyboardEvent<HTMLElement>) => {
				if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return
				e.preventDefault()
				const button = e.currentTarget
				move(id, ids.indexOf(id) + (e.key === 'ArrowUp' ? -1 : 1))
				// changer de place dans la page fait perdre le focus
				requestAnimationFrame(() => button.focus())
			},
			'aria-keyshortcuts': 'Alt+ArrowUp Alt+ArrowDown',
		}),
	}
}
