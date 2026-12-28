import { expect, test } from 'vitest'
import { MSG_FORMAT } from '@/utils/editor'
import { stringToBinaryString } from '@/utils/string'
import { displayPayload, formatJson, hexDump, previewPayload } from './format'

test("l'indentation JSON équivaut à celle de JSON.stringify", () => {
	for (const value of [{}, [], { a: [] }, { a: 1, b: [1, { c: 'x, y: {z}' }], d: null, e: 'gui"llemet\\' }, 'texte', -1.5e3, [[], {}]]) {
		expect(formatJson(JSON.stringify(value))).toBe(JSON.stringify(value, null, 2))
	}
})
test('un grand entier est affiché sans arrondi', () => {
	expect(displayPayload('{"id":9007199254740993}', MSG_FORMAT.JSON).text).toBe('{\n  "id": 9007199254740993\n}')
})
test('un faux JSON est montré en texte, accents compris', () => {
	expect(displayPayload(stringToBinaryString('Bœuf haché'), MSG_FORMAT.JSON)).toEqual({ text: 'Bœuf haché', language: 'plaintext', asText: true })
})
test('vidage hexadécimal et aperçu', () => {
	expect(hexDump('AB\x00\xff')).toBe(`00000000  ${'41 42 00 ff'.padEnd(47)}  AB..`)
	expect(previewPayload('a\n  b', MSG_FORMAT.TEXT)).toBe('a b')
	expect(previewPayload('\x01\x02', MSG_FORMAT.HEX)).toBe('01 02')
})
