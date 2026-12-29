import { createContext, useContext, type CSSProperties } from 'react'
import type { Connection } from '@/api/types'
import { t } from '@/i18n/fr'

export type Color = Connection['color']
export const isCustom = (color?: string): color is `#${string}` => /^#[0-9a-f]{6}$/i.test(color ?? '')

/** Attributs qui donnent la couleur d'une connexion à un élément et à son contenu (voir tokens.css). */
export function envProps(color?: Color): { 'data-env'?: string, style?: CSSProperties } {
	if (isCustom(color)) return { 'data-env': 'custom', style: { '--env': color } as CSSProperties }
	return color && color in t.connections.colors ? { 'data-env': color } : {}
}

/** Couleur de l'écran en cours : menus et dialogues s'affichent hors de lui et la reprennent d'ici. */
export const EnvColor = createContext<Color | undefined>(undefined)
export const useEnv = () => envProps(useContext(EnvColor))
