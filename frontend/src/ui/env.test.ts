import { expect, test } from 'vitest'
import { envProps, type Color } from './env'

test('une couleur vient de la palette ou est libre, le reste est ignoré', () => {
	expect(envProps('green')).toEqual({ 'data-env': 'green' })
	expect(envProps('#12aBef')).toEqual({ 'data-env': 'custom', style: { '--env': '#12aBef' } })
	for (const none of ['', undefined, '#12', 'inconnue', '#123456;x']) expect(envProps(none as Color)).toEqual({})
})
