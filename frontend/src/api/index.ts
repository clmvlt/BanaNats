import { sortConnections } from '@/features/connections/model'
import { del, get, getBlob, path, post, postVoid } from '@/lib/http'
import type { CddlSchema } from '@/types/Cbor'
import type { ProtoSchema } from '@/types/Protobuf'
import type {
	About, Bucket, CliImport, Config, Connection, ConsumerInfo, DeleteResult, FollowPage, KvEntry, Message,
	ObjectInfo, ObjectStore, StreamInfo,
} from './types'


export interface MessageFilter {
	subjects: string[]
	/** Nombre de messages ; négatif pour remonter vers les plus anciens. */
	interval: number
	startSeq?: number
	startTime?: string
}

export interface Outgoing {
	subject: string
	payload: string
	headers: Record<string, string[]>
}

/** Sans option, tout le stream est purgé ; `last` n'efface que les messages les plus récents. */
export interface PurgeOptions { last?: number }

const decode = <T extends { payload: string | null }>(m: T): T & { payload: string } => ({ ...m, payload: atob(m.payload ?? '') })
const encode = (m: Outgoing) => ({ ...m, payload: btoa(m.payload) })

export const connections = {
	list: async () => sortConnections(await get<Connection[]>('connection')),
	save: (c: Connection) => post<Connection>(c.id ? path`connection/${c.id}` : 'connection', c),
	remove: (id: string) => del(path`connection/${id}`),
	importCli: (dir: string) => post<CliImport>('connection/import/nats-cli', { path: dir }),
	publish: (id: string, message: Outgoing) => postVoid(path`connection/${id}/messages/publish`, encode(message)),
}

export const streams = {
	list: (c: string, signal?: AbortSignal) => get<StreamInfo[]>(path`connection/${c}/stream`, signal),
	get: (c: string, s: string) => get<StreamInfo>(path`connection/${c}/stream/${s}`),
	create: (c: string, config: Config) => post<StreamInfo>(path`connection/${c}/stream`, config),
	update: (c: string, s: string, config: Config) => post<StreamInfo>(path`connection/${c}/stream/${s}`, config),
	remove: (c: string, s: string) => del(path`connection/${c}/stream/${s}`),
	purge: (c: string, s: string, options: PurgeOptions) => postVoid(path`connection/${c}/stream/${s}/purge`, options),
	messages: async (c: string, s: string, filter: MessageFilter, signal?: AbortSignal) => {
		const query = new URLSearchParams({ interval: String(filter.interval) })
		if (filter.startTime) query.set('start_time', filter.startTime)
		else if (filter.startSeq !== undefined) query.set('seq_start', String(filter.startSeq))
		if (filter.subjects.length) query.set('subjects', filter.subjects.join(','))
		return (await get<Message[]>(`${path`connection/${c}/stream/${s}/messages`}?${query}`, signal)).map(decode)
	},
	/** Messages qui portent cette valeur d'en-tête, à partir de `startSeq` ; `next` donne la suite. */
	follow: async (c: string, s: string, header: string, value: string, startSeq: number, signal?: AbortSignal) => {
		const query = new URLSearchParams({ header, value, seq_start: String(startSeq) })
		const page = await get<FollowPage>(`${path`connection/${c}/stream/${s}/messages/follow`}?${query}`, signal)
		return { ...page, messages: page.messages.map(decode) }
	},
	deleteMessages: (c: string, s: string, seqs: number[]) =>
		post<DeleteResult>(path`connection/${c}/stream/${s}/messages/delete`, { seqs }),
}

export const consumers = {
	list: (c: string, s: string) => get<ConsumerInfo[]>(path`connection/${c}/stream/${s}/consumer`),
	create: (c: string, s: string, config: Config) => post<ConsumerInfo>(path`connection/${c}/stream/${s}/consumer`, config),
	update: (c: string, s: string, name: string, config: Config) => post<ConsumerInfo>(path`connection/${c}/stream/${s}/consumer/${name}`, config),
	remove: (c: string, s: string, name: string) => del(path`connection/${c}/stream/${s}/consumer/${name}`),
	pause: (c: string, s: string, name: string, until: string) =>
		post<ConsumerInfo>(path`connection/${c}/stream/${s}/consumer/${name}/pause_resume`, { action: 'pause', pause_until: until }),
	resume: (c: string, s: string, name: string) =>
		post<ConsumerInfo>(path`connection/${c}/stream/${s}/consumer/${name}/pause_resume`, { action: 'resume' }),
}

export const kv = {
	list: (c: string) => get<Bucket[]>(path`connection/${c}/kv`),
	get: (c: string, b: string) => get<Bucket>(path`connection/${c}/kv/${b}`),
	create: (c: string, config: Config) => post<Bucket>(path`connection/${c}/kv`, config),
	update: (c: string, b: string, config: Config) => post<Bucket>(path`connection/${c}/kv/${b}`, config),
	remove: (c: string, b: string) => del(path`connection/${c}/kv/${b}`),
	purgeDeleted: (c: string, b: string) => postVoid(path`connection/${c}/kv/${b}/purge_deleted`),
	keys: (c: string, b: string) => get<KvEntry[]>(path`connection/${c}/kv/${b}/key`),
	entry: async (c: string, b: string, key: string) => {
		const entry = decode(await get<KvEntry>(path`connection/${c}/kv/${b}/key/${key}`))
		return { ...entry, history: (entry.history ?? []).map(decode) }
	},
	put: (c: string, b: string, key: string, payload: string, ttl?: number) =>
		post<KvEntry>(path`connection/${c}/kv/${b}/key/${key}`, { payload: btoa(payload), ttl }),
	removeKey: (c: string, b: string, key: string) => del(path`connection/${c}/kv/${b}/key/${key}`),
	purgeKey: (c: string, b: string, key: string) => postVoid(path`connection/${c}/kv/${b}/key/${key}/purge`),
}

export const objects = {
	list: (c: string) => get<ObjectStore[]>(path`connection/${c}/obj`),
	get: (c: string, b: string) => get<ObjectStore>(path`connection/${c}/obj/${b}`),
	create: (c: string, config: Config) => post<ObjectStore>(path`connection/${c}/obj`, config),
	update: (c: string, b: string, config: Config) => post<ObjectStore>(path`connection/${c}/obj/${b}`, config),
	remove: (c: string, b: string) => del(path`connection/${c}/obj/${b}`),
	files: (c: string, b: string) => get<ObjectInfo[]>(path`connection/${c}/obj/${b}/object`),
	updateMeta: (c: string, b: string, name: string, meta: Partial<ObjectInfo>) => post<ObjectInfo>(path`connection/${c}/obj/${b}/object/${name}`, meta),
	upload: (c: string, b: string, file: File) => {
		const form = new FormData()
		form.append('payload', file)
		return postVoid(path`connection/${c}/obj/${b}/object/${file.name}/content`, form)
	},
	download: (c: string, b: string, name: string) => getBlob(path`connection/${c}/obj/${b}/object/${name}/content`),
	removeFile: (c: string, b: string, name: string) => del(path`connection/${c}/obj/${b}/object/${name}`),
}

export const app = {
	about: () => get<About>('about'),
	/** Installe la dernière version ; l'app se ferme puis redémarre. */
	update: () => postVoid('update'),
	protoSchemas: () => get<ProtoSchema[]>('proto'),
	cddlSchemas: () => get<CddlSchema[]>('cddl'),
}
