import { t } from '@/i18n/fr'

/** Un caractère refusé par NATS, pour chaque sorte de nom. */
export const FORBIDDEN = {
	/** Streams et consumers. */
	name: /[\s.*>/\\]/u,
	bucket: /[^A-Za-z0-9_-]/u,
	subject: /\s/u,
}

const label = (char: string) => /\s/.test(char) ? t.config.space : char === '.' ? t.config.dot : char

/** Retire les caractères interdits et explique lesquels. */
export function filterChars(value: string, forbidden: RegExp): { clean: string, error?: string } {
	const chars = [...value]
	const rejected = [...new Set(chars.filter(c => forbidden.test(c)).map(label))]
	if (!rejected.length) return { clean: value }
	return { clean: chars.filter(c => !forbidden.test(c)).join(''), error: t.config.forbidden(rejected.join(', ')) }
}
