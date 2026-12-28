import { describe, expect, it } from 'vitest'
import { fitColumns } from './columns'

const columns = [
	{ id: 'name', width: 'minmax(140px, 1fr)' }, { id: 'subjects', width: 'minmax(120px, 2fr)' },
	{ id: 'size', width: '90px' }, { id: 'date', width: '150px' }, { id: 'actions', width: '66px' },
]
const ids = (width: number) => fitColumns(columns, width, 40).map(c => c.id)

describe('fitColumns', () => {
	it('garde tout quand la place suffit', () => expect(ids(700)).toEqual(['name', 'subjects', 'size', 'date', 'actions']))
	it('efface les colonnes secondaires en partant de la droite', () => {
		expect(ids(600)).toEqual(['name', 'subjects', 'size', 'actions'])
		expect(ids(420)).toEqual(['name', 'subjects', 'actions'])
	})
	it('ne retire jamais les actions', () => expect(ids(0)).toEqual(['name', 'subjects', 'actions']))
})
