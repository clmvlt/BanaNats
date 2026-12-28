import { useSyncExternalStore } from 'react'
import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { MSG_FORMAT } from '@/utils/editor'
import type { AutoHeader } from './autoHeaders'

export type Theme = 'light' | 'dark' | 'system'

interface Prefs {
	theme: Theme
	/** Nombre de messages chargés à chaque page. */
	pageSize: number
	/** En-têtes ajoutés à chaque envoi. */
	autoHeaders: AutoHeader[]
	/** Derniers choix faits dans les écrans : format, tri, point de départ… */
	choices: Record<string, unknown>
}

export const usePrefs = create<Prefs>()(persist((): Prefs => ({ theme: 'system', pageSize: 100, autoHeaders: [], choices: {} }), { name: 'bananats-prefs' }))

const systemDark = window.matchMedia('(prefers-color-scheme: dark)')

export function useResolvedTheme(): 'light' | 'dark' {
	const theme = usePrefs(s => s.theme)
	const dark = useSyncExternalStore(
		cb => { systemDark.addEventListener('change', cb); return () => systemDark.removeEventListener('change', cb) },
		() => systemDark.matches,
	)
	return theme === 'system' ? (dark ? 'dark' : 'light') : theme
}

/** Comme `useState`, mais le choix est repris à la prochaine visite, même après un redémarrage. */
export function useSaved<T>(key: string, initial: T): [T, (value: T) => void] {
	const value = usePrefs(s => s.choices[key]) as T | undefined
	return [value === undefined ? initial : value, next => usePrefs.setState(s => ({ choices: { ...s.choices, [key]: next } }))]
}

/** Dernier format de lecture choisi, commun à tous les écrans. */
export const useFormat = () => useSaved('format', MSG_FORMAT.JSON)
