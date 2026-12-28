import { create } from 'zustand'

export type LogLevel = 'info' | 'success' | 'warning' | 'error'
export interface LogEntry { id: number, at: number, level: LogLevel, title: string, detail?: string }

const MAX_ENTRIES = 1000
let nextId = 1

/** Journal de la session : actions menées et erreurs rencontrées. */
export const useLog = create<{ entries: LogEntry[] }>(() => ({ entries: [] }))

export function log(level: LogLevel, title: string, detail?: string) {
	const entry = { id: nextId++, at: Date.now(), level, title, detail }
	useLog.setState(s => ({ entries: [entry, ...s.entries].slice(0, MAX_ENTRIES) }))
}
export const clearLog = () => useLog.setState({ entries: [] })
