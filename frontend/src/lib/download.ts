/** Propose l'enregistrement d'un fichier déjà reçu. */
export function saveBlob(blob: Blob, name: string) {
	const url = URL.createObjectURL(blob)
	const a = document.createElement('a')
	a.href = url
	a.download = name.split(/[/\\]/).pop() || 'fichier'
	a.click()
	setTimeout(() => URL.revokeObjectURL(url), 60_000)
}
