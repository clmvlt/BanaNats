import { useMemo, useState } from 'react'
import { t } from '@/i18n/fr'
import { CodeEditor } from '@/ui/CodeEditor'
import { toCborNotation } from '@/utils/cbor'
import { deriveShape } from '@/utils/cbor/shape'
import { useCddlSchema } from '../hooks/useCddlSchema'
import { DecodeError, SchemaBar, SchemaHeader } from '../SchemaBar'
import { styles } from '../styles'
import CborStructured from './CborStructured'

type View = 'fields' | 'json' | 'notation'
const VIEWS: [View, string][] = [['fields', t.payload.fields], ['json', 'JSON'], ['notation', t.payload.text]]

/** Contenu CBOR : champs nommés s'il respecte un schéma, sinon JSON. */
export function CborView({ payload, subject }: { payload: string, subject?: string }) {
	const cddl = useCddlSchema(payload, subject)
	const { decodedData, selectedSchema, selectedRule } = cddl
	const [view, setView] = useState<View>('fields')

	const field = useMemo(
		() => decodedData?.valid && selectedSchema?.content && selectedRule ? deriveShape(selectedSchema.content, selectedRule).field : undefined,
		[decodedData?.valid, selectedSchema?.content, selectedRule],
	)
	const notation = useMemo(() => view === 'notation' ? toCborNotation(payload) : '', [view, payload])
	const showing = field ? view : view === 'fields' ? 'json' : view
	const errors = decodedData?.validationErrors?.length ? decodedData.validationErrors
		: [decodedData?.error ?? selectedSchema?.error].filter(e => e !== undefined)

	return (
		<div style={styles.container}>
			{!cddl.showSchemaControls && selectedSchema && selectedRule
				? <SchemaHeader schema={selectedSchema.name} type={selectedRule} valid={decodedData?.valid} onChange={() => cddl.setShowSchemaControls(true)} />
				: <SchemaBar extension=".cddl" schemas={cddl.schemas} schemaId={cddl.selectedSchemaId} types={cddl.availableRules} type={selectedRule} loading={cddl.isLoadingSchemas}
					onSchema={cddl.setSelectedSchemaId} onType={cddl.setSelectedRule} onReload={() => void cddl.refreshSchemas()} onDetect={cddl.autoDetectRule}
					onDone={selectedSchema && selectedRule ? () => cddl.setShowSchemaControls(false) : undefined} />}
			{errors.length > 0 && <DecodeError title={decodedData?.validationErrors?.length ? t.payload.invalid : undefined} errors={errors} payload={payload} />}
			{decodedData?.dataJson && (
				<div style={styles.dataDisplay}>
					<div style={styles.viewSwitch}>
						<div style={styles.segmented}>
							{VIEWS.filter(([id]) => field || id !== 'fields').map(([id, label]) => (
								<button key={id} type="button" aria-pressed={id === showing} style={{ ...styles.segment, ...(id === showing ? styles.segmentOn : {}) }} onClick={() => setView(id)}>{label}</button>
							))}
						</div>
					</div>
					{showing === 'fields' && field
						? <CborStructured field={field} payload={payload} />
						: <CodeEditor readOnly language={showing === 'json' ? 'json' : 'plaintext'} value={showing === 'json' ? decodedData.dataJson : notation} />}
				</div>
			)}
		</div>
	)
}
