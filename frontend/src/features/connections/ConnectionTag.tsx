import { useQuery } from '@tanstack/react-query'
import { connections } from '@/api'
import { css } from '@/ui'
import { envProps } from '@/ui/env'

export const useConnection = (id?: string) => useQuery({ queryKey: ['connections'], queryFn: connections.list }).data?.find(c => c.id === id)

/** Nom de la connexion dans sa couleur, à côté des boutons d'envoi. Rien si elle n'a pas de couleur. */
export function ConnectionTag({ conn }: { conn: string }) {
	const connection = useConnection(conn)
	if (!connection?.color) return null
	return <span className={css.connectionTag} {...envProps(connection.color)} title={connection.hosts?.join(', ')}><span className={css.envDot} /><span>{connection.name}</span></span>
}
