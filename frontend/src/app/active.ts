import { useParentTabState } from 'react-resizable-panels'

/** Vrai quand l'onglet qui contient le composant est affiché : les autres restent montés mais masqués. */
export const useTabActive = () => useParentTabState()?.isVisible ?? true
