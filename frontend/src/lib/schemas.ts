import { create } from 'zustand'
import { app } from '@/api'
import type { CddlSchema } from '@/types/Cbor'
import type { ProtoSchema } from '@/types/Protobuf'
import { prepareCddlSchema } from '@/utils/cbor'
import { createUnifiedProtoRoot, parseProtoSchema } from '@/utils/protobuf'
import { log } from './log'

interface SchemaState { cddl: CddlSchema[], proto: ProtoSchema[], isLoading: boolean }

/** Schémas .cddl et .proto servis par l'API, lus dans le dossier de données. */
export const useSchemas = create<SchemaState>(() => ({ cddl: [], proto: [], isLoading: false }))

export async function loadSchemas(): Promise<void> {
	if (useSchemas.getState().isLoading) return
	useSchemas.setState({ isLoading: true })
	try {
		const [cddl, proto] = await Promise.all([app.cddlSchemas(), app.protoSchemas()])
		const root = createUnifiedProtoRoot(proto)
		const next = {
			cddl: cddl.map(prepareCddlSchema),
			proto: proto.map(schema => {
				const parsed = parseProtoSchema(schema.content, schema.name)
				return { ...schema, root: parsed.root ? root : null, error: parsed.root ? undefined : parsed.error }
			}),
		}
		for (const s of [...next.cddl, ...next.proto]) if (s.error) log('error', s.name, s.error)
		useSchemas.setState(next)
	} catch (e) {
		log('error', 'Schémas', String(e))
	} finally {
		useSchemas.setState({ isLoading: false })
	}
}
