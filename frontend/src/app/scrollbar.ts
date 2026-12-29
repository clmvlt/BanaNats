import css from './app.module.css'

/*
 * Barres de défilement en forme de banane. Le curseur est fait de trois images : la queue et le
 * bout gardent leur taille, seul le milieu s'étire. Trop court pour les deux, il rétrécit en entier.
 */

type State = 'rest' | 'hover' | 'grab'
type Palette = Record<State | 'ridge' | 'stem' | 'tip', string>

const OUTLINE = '#2b2110'
const LIGHT: Palette = { rest: '#ffd42a', hover: '#ffe15c', grab: '#ffc400', ridge: '#b98200', stem: '#7d5700', tip: OUTLINE }
/** Crème : la barre latérale claire est déjà jaune. */
const SIDEBAR: Palette = { ...LIGHT, rest: '#fff3b0', hover: '#fffbe3', grab: '#ffe98a' }
const DARK: Palette = { rest: '#f7c91f', hover: '#ffdb4d', grab: '#ffbe0a', ridge: '#a87400', stem: '#a87a2a', tip: '#8a6426' }

/** Image de 16px de large, dessinée debout ; `flat` la couche, les bouts vers le haut. */
function image(length: number, shapes: string, flat: boolean, stretch = false) {
	const [w, h] = flat ? [length, 16] : [16, length]
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"${stretch ? ' preserveAspectRatio="none"' : ''}>`
		+ (flat ? `<g transform="matrix(0 -1 1 0 0 16)">${shapes}</g>` : shapes) + '</svg>'
	return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`
}

function banana(palette: Palette, state: State, flat: boolean): string {
	const skin = `fill="${palette[state]}" stroke="${OUTLINE}" stroke-width="1.5" stroke-linejoin="round"`
	const ridge = `fill="none" stroke="${palette.ridge}" stroke-width="1.5" stroke-linecap="round"`
	const cap = `stroke="${OUTLINE}" stroke-width="1.5" stroke-linejoin="round"`
	const stem = image(22, `<path d="M2.5 23C2.5 15 7.5 13 8.3 6H13.2C14 12 12.5 16 12.5 23" ${skin}/><path d="M8.3 6L8 1.7Q10.5 .5 13 1.4L13.2 6Z" fill="${palette.stem}" ${cap}/><path d="M6 23C6 17 10 14.5 10.8 9.5" ${ridge}/>`, flat)
	const tip = image(20, `<path d="M2.5 -1C2.5 7 5 12 8.5 15.5L13 12.5C12.6 9 12.5 5 12.5 -1" ${skin}/><path d="M8.5 15.5C10 18.5 13 19.5 14 17.5C15 15.5 14 13.5 13 12.5Z" fill="${palette.tip}" ${cap}/><path d="M6 -1C6 5 7.5 9 9.5 11.5" ${ridge}/>`, flat)
	const middle = image(10, `<rect x="2.5" y="-5" width="10" height="20" ${skin}/><path d="M6 -5V15" ${ridge}/>`, flat, true)
	// attrapée, elle mûrit
	const spots = image(24, `<g fill="${palette.stem}"><ellipse cx="9.5" cy="4" rx="1.2" ry="1.8"/><ellipse cx="8.8" cy="13" rx=".9" ry="1.3"/><ellipse cx="10.2" cy="20" rx="1" ry="1.5"/></g>`, flat)
	const size = (length: string) => flat ? `${length} 16px` : `16px ${length}`
	return [
		...(state === 'grab' ? [`${spots} center / ${size('min(24px, 40%)')} no-repeat`] : []),
		`${stem} ${flat ? 'left' : 'top'} / ${size('min(22px, 52.4%)')} no-repeat`,
		`${tip} ${flat ? 'right' : 'bottom'} / ${size('min(20px, 47.6%)')} no-repeat`,
		`${middle} ${flat ? '21px 0' : '0 21px'} / ${size('calc(100% - 40px)')} no-repeat`,
	].join(', ')
}

function thumbs(scope: string, palette: Palette): string {
	const rules: string[] = []
	for (const flat of [false, true]) {
		const axis = flat ? 'horizontal' : 'vertical'
		const native = `${scope} ::-webkit-scrollbar-thumb:${axis}`
		// Monaco dessine ses propres barres
		const monaco = `${scope} .monaco-editor .monaco-scrollable-element > .scrollbar.${axis} > .slider`
		rules.push(
			`${native}, ${monaco} { background: ${banana(palette, 'rest', flat)}; }`,
			`${native}:hover, ${monaco}:hover { background: ${banana(palette, 'hover', flat)}; }`,
			`${native}:active, ${monaco}.active { background: ${banana(palette, 'grab', flat)}; }`,
		)
	}
	return rules.join('\n')
}

export function installScrollbars() {
	const style = document.createElement('style')
	style.dataset.scrollbars = ''
	style.textContent = [
		'::-webkit-scrollbar { width: 16px; height: 16px; background: transparent; }',
		'::-webkit-scrollbar-track, ::-webkit-scrollbar-corner { background: transparent; }',
		'::-webkit-scrollbar-button { display: none; }',
		'::-webkit-scrollbar-thumb:vertical { min-height: 42px; }',
		'::-webkit-scrollbar-thumb:horizontal { min-width: 42px; }',
		// `html` et non `:root` : Chromium ignore `:root` devant `::-webkit-scrollbar-thumb:vertical`
		thumbs('html', LIGHT),
		thumbs(`html .${css.sidebar}`, SIDEBAR),
		thumbs("html[data-theme='dark']", DARK),
		thumbs(`html[data-theme='dark'] .${css.sidebar}`, DARK),
	].join('\n')
	document.head.querySelector('style[data-scrollbars]')?.remove()
	document.head.append(style)
}
