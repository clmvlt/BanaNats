import type { Config } from '@/api/types'
import { t } from '@/i18n/fr'
import { FORBIDDEN } from './chars'
import type { ConfigField, ConfigSection } from './ConfigForm'

const f = t.fields
const storage: ConfigField = { key: 'storage', label: f.storage, kind: 'select', createOnly: true, options: [['file', f.storageFile], ['memory', f.storageMemory]] }
const replicas: ConfigField = { key: 'num_replicas', label: f.replicas, kind: 'number' }
const description: ConfigField = { key: 'description', label: f.description, kind: 'text' }
const metadata: ConfigSection = { title: f.metadata, fields: [{ key: 'metadata', label: f.metadata, kind: 'map', help: f.metadataHelp }] }

export const newStream: Config = {
	name: '', subjects: [], retention: 'limits', storage: 'file', discard: 'old', num_replicas: 1, compression: 'none',
	max_consumers: -1, max_msgs: -1, max_bytes: -1, max_msgs_per_subject: -1, max_msg_size: -1, max_age: 0,
	allow_direct: true, mirror_direct: false,
}
export const streamSections: ConfigSection[] = [
	{ title: f.essential, stacked: true, fields: [
		{ key: 'name', label: f.name, kind: 'name', createOnly: true, placeholder: f.nameExample },
		{ key: 'subjects', label: f.subjects, kind: 'subjects', placeholder: f.subjectExample },
	] },
	{ title: f.general, fields: [
		description,
		{ key: 'retention', label: f.retention, kind: 'select', createOnly: true, options: [['limits', f.retentionLimits], ['interest', f.retentionInterest], ['workqueue', f.retentionWork]] },
		storage, replicas,
		{ key: 'compression', label: f.compression, kind: 'select', options: [['none', f.compressionNone], ['s2', 'S2']] },
		{ key: 'discard', label: f.discard, kind: 'select', options: [['old', f.discardOld], ['new', f.discardNew]] },
	] },
	{ title: f.limits, fields: [
		{ key: 'max_msgs', label: f.maxMsgs, kind: 'number', empty: -1 },
		{ key: 'max_msgs_per_subject', label: f.maxPerSubject, kind: 'number', empty: -1 },
		{ key: 'max_bytes', label: f.maxBytes, kind: 'bytes', empty: -1 },
		{ key: 'max_msg_size', label: f.maxMsgSize, kind: 'bytes', empty: -1 },
		{ key: 'max_age', label: f.maxAge, kind: 'duration' },
		{ key: 'max_consumers', label: f.maxConsumers, kind: 'number', empty: -1, createOnly: true },
		{ key: 'duplicate_window', label: f.duplicateWindow, kind: 'duration' },
	] },
	{ title: f.protection, fields: [
		{ key: 'deny_delete', label: f.denyDelete, kind: 'switch', createOnly: true, help: f.denyDeleteHelp },
		{ key: 'deny_purge', label: f.denyPurge, kind: 'switch', createOnly: true, help: f.denyPurgeHelp },
	] },
	{ title: f.advanced, fields: [
		{ key: 'allow_direct', label: f.allowDirect, kind: 'switch' },
		{ key: 'allow_rollup_hdrs', label: f.allowRollup, kind: 'switch' },
		{ key: 'allow_msg_ttl', label: f.allowMsgTtl, kind: 'switch' },
		{ key: 'no_ack', label: f.noAck, kind: 'switch' },
		{ key: 'discard_new_per_subject', label: f.discardPerSubject, kind: 'switch', showIf: c => c.discard === 'new' },
		{ key: 'subject_delete_marker_ttl', label: f.markerTtl, kind: 'duration', showIf: c => !!c.allow_msg_ttl },
	] },
	metadata,
]

export const newConsumer: Config = { durable_name: '', deliver_policy: 'all', ack_policy: 'explicit', replay_policy: 'instant', ack_wait: 30e9, max_deliver: -1, num_replicas: 0 }
const isPush = (c: Config) => !!c.deliver_subject
export const consumerSections: ConfigSection[] = [
	{ title: f.general, fields: [
		{ key: 'durable_name', label: f.name, kind: 'name', createOnly: true, placeholder: f.consumerExample },
		description,
		{ key: 'filter_subject', label: f.filterSubject, kind: 'text', showIf: c => !(c.filter_subjects as string[] | undefined)?.length },
		{ key: 'filter_subjects', label: f.filterSubjects, kind: 'subjects', placeholder: f.subjectExample, showIf: c => !c.filter_subject },
	] },
	{ title: f.delivery, fields: [
		{ key: 'deliver_policy', label: f.deliverPolicy, kind: 'select', createOnly: true, options: [
			['all', f.deliverAll], ['last', f.deliverLast], ['new', f.deliverNew], ['last_per_subject', f.deliverLastPerSubject],
			['by_start_sequence', f.deliverBySeq], ['by_start_time', f.deliverByTime]] },
		{ key: 'opt_start_seq', label: f.startSeq, kind: 'number', createOnly: true, showIf: c => c.deliver_policy === 'by_start_sequence' },
		{ key: 'opt_start_time', label: f.startTime, kind: 'datetime', createOnly: true, showIf: c => c.deliver_policy === 'by_start_time' },
		{ key: 'replay_policy', label: f.replay, kind: 'select', createOnly: true, options: [['instant', f.replayInstant], ['original', f.replayOriginal]] },
		{ key: 'headers_only', label: f.headersOnly, kind: 'switch' },
	] },
	{ title: f.acks, fields: [
		{ key: 'ack_policy', label: f.ackPolicy, kind: 'select', createOnly: true, options: [['explicit', f.ackExplicit], ['all', f.ackAll], ['none', f.ackNone]] },
		{ key: 'ack_wait', label: f.ackWait, kind: 'duration' },
		{ key: 'max_deliver', label: f.maxDeliver, kind: 'number', empty: -1 },
		{ key: 'max_ack_pending', label: f.maxAckPending, kind: 'number' },
	] },
	{ title: f.pull, fields: [
		{ key: 'max_waiting', label: f.maxWaiting, kind: 'number', createOnly: true, showIf: c => !isPush(c) },
		{ key: 'max_batch', label: f.maxBatch, kind: 'number', showIf: c => !isPush(c) },
		{ key: 'max_expires', label: f.maxExpires, kind: 'duration', showIf: c => !isPush(c) },
		{ key: 'max_bytes', label: f.maxRequestBytes, kind: 'bytes', showIf: c => !isPush(c) },
	] },
	{ title: f.push, fields: [
		{ key: 'deliver_group', label: f.deliverGroup, kind: 'text', createOnly: true, showIf: isPush },
		{ key: 'rate_limit_bps', label: f.rateLimit, kind: 'number', showIf: isPush },
		{ key: 'idle_heartbeat', label: f.heartbeat, kind: 'duration', showIf: isPush },
		{ key: 'flow_control', label: f.flowControl, kind: 'switch', showIf: isPush },
	] },
	{ title: f.advanced, fields: [
		{ key: 'inactive_threshold', label: f.inactive, kind: 'duration' },
		replicas,
		{ key: 'mem_storage', label: f.memStorage, kind: 'switch' },
	] },
	metadata,
]

export const newBucket: Config = { bucket: '', history: 1, storage: 'file', num_replicas: 1, compression: false, max_bytes: -1, max_value_size: -1, ttl: 0 }
export const bucketSections: ConfigSection[] = [
	{ title: f.general, fields: [
		{ key: 'bucket', label: f.name, kind: 'name', forbidden: FORBIDDEN.bucket, createOnly: true, help: f.bucketHelp, placeholder: f.bucketExample },
		description,
		{ key: 'history', label: f.history, kind: 'number', help: f.historyHelp },
		{ key: 'ttl', label: f.ttl, kind: 'duration' },
		storage, replicas,
		{ key: 'compression', label: f.compression, kind: 'switch' },
	] },
	{ title: f.limits, fields: [
		{ key: 'max_bytes', label: f.maxBytes, kind: 'bytes', empty: -1 },
		{ key: 'max_value_size', label: f.maxValueSize, kind: 'bytes', empty: -1 },
		{ key: 'limit_marker_ttl', label: f.markerTtl, kind: 'duration', help: f.markerHelp },
	] },
	metadata,
]

export const newStore: Config = { bucket: '', storage: 'file', num_replicas: 1, compression: false, max_bytes: -1, max_age: 0 }
export const storeSections: ConfigSection[] = [
	{ title: f.general, fields: [
		{ key: 'bucket', label: f.name, kind: 'name', forbidden: FORBIDDEN.bucket, createOnly: true, help: f.bucketHelp, placeholder: f.bucketExample },
		description,
		{ key: 'max_age', label: f.ttl, kind: 'duration' },
		{ key: 'max_bytes', label: f.maxBytes, kind: 'bytes', empty: -1 },
		storage, replicas,
		{ key: 'compression', label: f.compression, kind: 'switch' },
	] },
	metadata,
]
