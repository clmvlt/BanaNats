const GAP = 12

/** Plus petite largeur, en pixels, d'une ligne avec ces colonnes. */
export const minRowWidth = (columns: { width: string }[], extra: number) =>
	columns.reduce((sum, c) => sum + Number(/(\d+)px/.exec(c.width)?.[1] ?? 0) + GAP, extra)

/**
 * Colonnes qui tiennent dans `width`. Les colonnes secondaires (de largeur fixe) s'effacent
 * en partant de la droite ; la première et les actions restent toujours visibles.
 */
export function fitColumns<C extends { id: string, width: string }>(columns: C[], width: number, extra: number): C[] {
	const kept = [...columns]
	for (let i = kept.length - 1; i > 0 && minRowWidth(kept, extra) > width; i--)
		if (kept[i].id !== 'actions' && kept[i].width.endsWith('px')) kept.splice(i, 1)
	return kept
}
