interface WailsWindow { runtime?: { BrowserOpenURL?: (url: string) => void } }

/** Ouvre un lien dans le navigateur, y compris depuis l'app de bureau. */
export function openExternal(url: string) {
	const open = (window as WailsWindow).runtime?.BrowserOpenURL
	if (open) open(url)
	else window.open(url, '_blank', 'noopener')
}
