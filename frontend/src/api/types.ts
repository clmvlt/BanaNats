/** Types de l'API Go, au format exact du JSON échangé (snake_case, durées en nanosecondes). */

export type AuthMode =
	| 'auth_none' | 'auth_token' | 'auth_user_password' | 'auth_nkey'
	| 'auth_jwt' | 'auth_jwt_bearer' | 'auth_creds_file'

export interface Auth {
	active: boolean
	mode: AuthMode
	username: string
	password: string
	token: string
	jwt: string
	n_key_seed: string
	creds: string
}

export interface Subscription { subject: string }

/** Repère visuel d'une connexion ; les teintes sont dans tokens.css. */
export type ConnectionColor = 'green' | 'teal' | 'blue' | 'purple' | 'pink' | 'red' | 'orange' | 'gray'

export interface Connection {
	id: string
	name: string
	/** Teinte de la palette, ou couleur libre au format #rrggbb. */
	color: ConnectionColor | `#${string}` | ''
	hosts: string[] | null
	inbox_prefix: string
	subscriptions: Subscription[] | null
	auth: Auth[] | null
	tls_auth: {
		enabled: boolean
		cert_path: string
		key_path: string
		ca_path: string
		handshake_first: boolean
	}
	metrics: {
		http_source: { active: boolean, url: string }
		nats_source: { active: boolean, auth: Auth }
	}
	metadata: Record<string, string> | null
}

export interface CliImport {
	connections: Connection[]
	imports: { name: string, path: string, error?: unknown }[]
}

/** Les configurations gardent leurs champs inconnus : une mise à jour ne doit rien effacer. */
export type Config = Record<string, unknown>

export interface StreamConfig extends Config {
	name: string
	subjects?: string[]
	retention?: 'limits' | 'interest' | 'workqueue'
	storage?: 'file' | 'memory'
	deny_delete?: boolean
	deny_purge?: boolean
	sealed?: boolean
}

export interface StreamState {
	messages: number
	bytes: number
	first_seq: number
	first_ts: string
	last_seq: number
	last_ts: string
	consumer_count: number
	num_deleted?: number
	num_subjects?: number
	subjects?: Record<string, number>
}

export interface StreamInfo {
	config: StreamConfig
	state: StreamState
	created: string
}

/** Message NATS ; `payload` est une chaîne binaire (un caractère par octet). */
export interface Message {
	subject: string
	payload: string
	seq_num: number
	received_at: string
	headers: Record<string, string[]> | null
}

/** Une partie d'un stream, lue à la recherche d'un en-tête. */
export interface FollowPage {
	messages: Message[]
	next: number
	done: boolean
}

export interface DeleteResult {
	deleted: number[]
	failed: { seq: number, error: string }[]
}

export interface ConsumerInfo {
	stream_name: string
	name: string
	created: string
	config: Config & { durable_name?: string, filter_subject?: string, filter_subjects?: string[], deliver_subject?: string, ack_policy?: string, description?: string }
	delivered: { consumer_seq: number, stream_seq: number, last_active?: string }
	ack_floor: { consumer_seq: number, stream_seq: number, last_active?: string }
	num_ack_pending: number
	num_redelivered: number
	num_waiting: number
	num_pending: number
	paused?: boolean
}

export interface Bucket {
	bucket: string
	values: number
	history: number
	ttl: number
	backing_store: string
	bytes: number
	compressed: boolean
	config: Config | null
}

export interface KvEntry {
	key: string
	payload: string
	last_update: string
	operation: 'KeyValuePutOp' | 'KeyValueDeleteOp' | 'KeyValuePurgeOp'
	revision: number
	is_deleted: boolean
	history: KvEntry[] | null
}

export interface ObjectStore {
	bucket: string
	description: string
	ttl: number
	storage_type: string
	replicas: number
	sealed: boolean
	size: number
	compressed: boolean
	config: Config | null
}

export interface ObjectInfo {
	name: string
	description?: string
	headers?: Record<string, string[]>
	metadata?: Record<string, string>
	options?: unknown
	bucket: string
	nuid: string
	size: number
	mtime: string
	chunks: number
	digest?: string
	deleted?: boolean
}

export interface About {
	current_version: string
	latest_version: string
	should_update: boolean
	/** Faux dans un navigateur, ou si l'app ne peut pas se remplacer elle-même. */
	can_install: boolean
}
