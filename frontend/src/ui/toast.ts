import { create } from 'zustand'

export interface Toast { id: number, level: 'success' | 'error', title: string, detail?: string }
let nextId = 1

export const useToasts = create<{ items: Toast[] }>(() => ({ items: [] }))
export const dismiss = (id: number) => useToasts.setState(s => ({ items: s.items.filter(t => t.id !== id) }))

export function toast(level: Toast['level'], title: string, detail?: string) {
	const id = nextId++
	useToasts.setState(s => ({ items: [...s.items, { id, level, title, detail }].slice(-4) }))
	setTimeout(() => dismiss(id), level === 'error' ? 9000 : 4000)
}
