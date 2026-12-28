import { QueryCache, QueryClient, useMutation } from '@tanstack/react-query'
import { toast } from '@/ui/toast'
import { t } from '@/i18n/fr'
import { ApiError } from './http'
import { log } from './log'

/** Texte lisible d'une erreur ; les messages de NATS restent tels quels, sauf ceux d'une coupure. */
export function messageOf(e: unknown): string {
	const message = e instanceof Error ? e.message : String(e)
	if (/context deadline exceeded|nats: timeout|connection closed/i.test(message)) return t.common.noAnswer
	return message === 'Failed to fetch' ? t.common.noBackend : message
}

export const queryClient = new QueryClient({
	queryCache: new QueryCache({ onError: (e, q) => log('error', String(q.queryKey.slice(1).join(' › ')), messageOf(e)) }),
	defaultOptions: {
		queries: {
			staleTime: 5000,
			// une réponse de l'API est définitive ; seule une coupure réseau mérite un nouvel essai
			retry: (count, e) => !(e instanceof ApiError) && count < 2,
		},
	},
})

/**
 * Action de l'utilisateur : notifie le résultat, le journalise et rafraîchit les données touchées.
 * Les clés sont [connexion, type, nom] ; invalider un préfixe rafraîchit tout ce qu'il contient.
 */
export function useAction<V = void, R = unknown>(
	run: (variables: V) => Promise<R>,
	options: { done?: string | ((result: R, variables: V) => string | undefined), failed: string, refresh?: unknown[][], onSuccess?: (result: R, variables: V) => void },
) {
	const refresh = () => { for (const queryKey of options.refresh ?? []) void queryClient.invalidateQueries({ queryKey }) }
	return useMutation({
		mutationFn: run,
		onSuccess: (result, variables) => {
			refresh()
			const text = typeof options.done === 'function' ? options.done(result, variables) : options.done
			if (text) { toast('success', text); log('success', text) }
			options.onSuccess?.(result, variables)
		},
		onError: e => {
			// une action interrompue a pu en faire une partie
			refresh()
			toast('error', options.failed, messageOf(e))
			log('error', options.failed, messageOf(e))
		},
	})
}
