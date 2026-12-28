import { toCborNotation } from '@/utils/cbor'
import { MSG_FORMAT } from '@/utils/editor'
import { binaryStringToString, isUtf8 } from '@/utils/string'

const PREVIEW = 300
const hex = (c: string) => c.charCodeAt(0).toString(16).padStart(2, '0')

/** Vidage hexadécimal classique : position, seize octets, texte lisible. */
export function hexDump(payload: string): string {
	const lines: string[] = []
	for (let i = 0; i < payload.length; i += 16) {
		const row = payload.slice(i, i + 16)
		lines.push(`${i.toString(16).padStart(8, '0')}  ${Array.from(row, hex).join(' ').padEnd(47)}  ${row.replace(/[^\x20-\x7e]/g, '.')}`)
	}
	return lines.join('\n')
}

/** Contenu tel que l'éditeur l'affiche ; `asText` signale un faux JSON. */
export function displayPayload(payload: string, format: MSG_FORMAT): { text: string, language: string, asText?: boolean } {
	switch (format) {
		case MSG_FORMAT.HEX: return { text: hexDump(payload), language: 'plaintext' }
		case MSG_FORMAT.BASE64: return { text: btoa(payload), language: 'plaintext' }
		case MSG_FORMAT.XML:
		case MSG_FORMAT.HTML: return { text: binaryStringToString(payload), language: format }
		case MSG_FORMAT.JSON: {
			const text = binaryStringToString(payload)
			try {
				JSON.parse(text)
				return { text: formatJson(text), language: 'json' }
			} catch {
				return { text, language: 'plaintext', asText: true }
			}
		}
		default: return { text: binaryStringToString(payload), language: 'plaintext' }
	}
}

/** Texte à éditer, ou `null` si ce format abîmerait le contenu. */
export function editableText(payload: string, format: MSG_FORMAT): string | null {
	if (format === MSG_FORMAT.CBOR) return payload && toCborNotation(payload)
	return isUtf8(payload) ? displayPayload(payload, format).text : null
}

/**
 * Indente un JSON valide sans le relire : `JSON.parse` arrondirait les entiers
 * au-delà de 2^53 et l'on afficherait une valeur que le message ne contient pas.
 */
export function formatJson(json: string): string {
	let out = '', depth = 0
	const newline = () => '\n' + '  '.repeat(depth)
	// chaînes, ponctuation, puis nombres et mots-clés ; les espaces sont ignorés
	const tokens = json.match(/"(?:[^"\\]|\\.)*"|[[\]{},:]|[^\s[\]{},:"]+/g) ?? []
	tokens.forEach((token, i) => {
		const previous = tokens[i - 1]
		if (token === '}' || token === ']') {
			depth--
			out += (previous === '{' || previous === '[' ? '' : newline()) + token
			return
		}
		if (previous === '{' || previous === '[') out += newline()
		out += token
		if (token === '{' || token === '[') depth++
		else if (token === ',') out += newline()
		else if (token === ':') out += ' '
	})
	return out
}

/** Une ligne d'aperçu pour les listes ; seul le début du contenu est lu. */
export function previewPayload(payload: string, format: MSG_FORMAT): string {
	if (format === MSG_FORMAT.HEX) return Array.from(payload.slice(0, 64), hex).join(' ')
	if (format === MSG_FORMAT.BASE64) return btoa(payload.slice(0, PREVIEW))
	return binaryStringToString(payload.slice(0, PREVIEW)).replace(/\s+/g, ' ')
}
