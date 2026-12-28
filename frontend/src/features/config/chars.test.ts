import { describe, expect, it } from 'vitest'
import { filterChars, FORBIDDEN } from './chars'

describe('filterChars', () => {
	it('laisse passer un nom valide', () => expect(filterChars('CommandesAtelier_2', FORBIDDEN.name)).toEqual({ clean: 'CommandesAtelier_2' }))
	it('refuse chaque caractère interdit dans un nom', () => {
		for (const char of [' ', '\t', '.', '*', '>', '/', '\\']) {
			const { clean, error } = filterChars(`A${char}B`, FORBIDDEN.name)
			expect(clean).toBe('AB')
			expect(error).toBeTruthy()
		}
	})
	it('nomme une seule fois chaque caractère retiré', () =>
		expect(filterChars('a b c*.', FORBIDDEN.name)).toEqual({ clean: 'abc', error: "Vous ne pouvez pas utiliser l'espace, *, le point." }))
	it('limite un bucket aux lettres, chiffres et tirets', () => expect(filterChars('été-1_a', FORBIDDEN.bucket).clean).toBe('t-1_a'))
	it('garde les points et les jokers des subjects', () => expect(filterChars('orders.*. >', FORBIDDEN.subject).clean).toBe('orders.*.>'))
})
