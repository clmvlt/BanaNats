import dayjs from 'dayjs'

const integers = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 0 })
const decimals = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 })

export const formatNumber = (n: number | null | undefined) => n == null ? '–' : integers.format(n)

export function formatBytes(bytes: number | null | undefined): string {
	if (bytes == null) return '–'
	const units = ['o', 'Kio', 'Mio', 'Gio', 'Tio']
	let value = bytes, unit = 0
	while (Math.abs(value) >= 1024 && unit < units.length - 1) { value /= 1024; unit++ }
	return `${decimals.format(value)} ${units[unit]}`
}

/** Go envoie `0001-01-01T00:00:00Z` pour une date absente. */
export function formatDate(date: string | number | null | undefined): string {
	if (!date) return '–'
	const d = dayjs(date)
	return d.isValid() && d.year() > 1 ? d.format('DD/MM/YYYY HH:mm:ss') : '–'
}

/** Clé de tri d'une date RFC 3339 : Go écrit les fractions de seconde sans leurs zéros finaux. */
export function dateKey(date: string): string {
	const nanos = (/\.(\d+)/.exec(date)?.[1] ?? '').padEnd(9, '0')
	return `${Date.parse(date.replace(/\.\d+/, '')) / 1000}.${nanos}`
}

export const NS = { ms: 1e6, s: 1e9, min: 60e9, h: 3600e9, j: 86400e9 } as const
export type DurationUnit = keyof typeof NS

/** Plus grande unité qui exprime la durée sans décimale. */
export function splitDuration(ns: number): { value: number, unit: DurationUnit } {
	const unit = (['j', 'h', 'min', 's'] as const).find(u => ns % NS[u] === 0) ?? 'ms'
	return { value: ns / NS[unit], unit }
}
export function formatDuration(ns: number | null | undefined): string {
	if (!ns) return '–'
	const { value, unit } = splitDuration(ns)
	return `${decimals.format(value)} ${unit}`
}

export const BYTES = { o: 1, Kio: 1024, Mio: 1024 ** 2, Gio: 1024 ** 3, Tio: 1024 ** 4 } as const
export type ByteUnit = keyof typeof BYTES
export function splitBytes(bytes: number): { value: number, unit: ByteUnit } {
	const unit = (['Tio', 'Gio', 'Mio', 'Kio'] as const).find(u => bytes % BYTES[u] === 0) ?? 'o'
	return { value: bytes / BYTES[unit], unit }
}
