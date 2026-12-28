import type { PurgeOptions } from '@/api'

export type PurgeMode = 'all' | 'last'

/** Traduit la saisie en options, ou `null` si elle est incomplète : une purge partielle ne doit jamais devenir totale. */
export function purgeOptions(mode: PurgeMode, amount: string): PurgeOptions | null {
	if (mode === 'all') return {}
	const last = /^[1-9]\d*$/.test(amount) ? Number(amount) : 0
	return Number.isSafeInteger(last) && last > 0 ? { last } : null
}

export const purgeCount = (messages: number, { last }: PurgeOptions) => last === undefined ? messages : Math.min(messages, last)
