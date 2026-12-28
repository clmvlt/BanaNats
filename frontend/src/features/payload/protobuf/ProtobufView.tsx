import { t } from '@/i18n/fr'
import { CodeEditor } from '@/ui/CodeEditor'
import { useProtobufSchema } from '../hooks/useProtobufSchema'
import { DecodeError, SchemaBar, SchemaHeader } from '../SchemaBar'
import { styles } from '../styles'

/** Contenu Protobuf, lu avec le schéma détecté ou choisi. */
export function ProtobufView({ payload, subject }: { payload: string, subject?: string }) {
	const proto = useProtobufSchema(payload, subject)
	const { decodedData, selectedSchema, selectedMessageType } = proto
	const chosen = !!selectedSchema && !!selectedMessageType
	const error = decodedData?.error ?? selectedSchema?.error

	return (
		<div style={styles.container}>
			{chosen && !proto.showSchemaControls
				? <SchemaHeader schema={selectedSchema.name} type={selectedMessageType} onChange={() => proto.setShowSchemaControls(true)} />
				: <SchemaBar extension=".proto" schemas={proto.schemas} schemaId={proto.selectedSchemaId} types={proto.availableMessageTypes} type={selectedMessageType} loading={proto.isLoadingSchemas}
					onSchema={proto.setSelectedSchemaId} onType={proto.setSelectedMessageType} onReload={() => void proto.refreshSchemas()} onDetect={proto.autoDetectMessageType}
					onDone={chosen ? () => proto.setShowSchemaControls(false) : undefined} />}
			{error && <DecodeError errors={[error]} payload={payload} />}
			{decodedData?.success && decodedData.data
				? <div style={styles.dataDisplay}><CodeEditor readOnly language="json" value={decodedData.dataJson || JSON.stringify(decodedData.data, null, 2)} /></div>
				: !error && <div style={styles.placeholder}>{t.payload.protoHint}</div>}
		</div>
	)
}
