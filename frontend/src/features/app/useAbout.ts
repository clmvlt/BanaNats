import { useQuery } from '@tanstack/react-query'
import { app } from '@/api'

const SIX_HOURS = 6 * 3600_000

/** Version de l'app et dernière version publiée, vérifiée de temps en temps. */
export const useAbout = () => useQuery({ queryKey: ['about'], queryFn: app.about, staleTime: 3600_000, refetchInterval: SIX_HOURS, refetchIntervalInBackground: true })
