import { useMemo } from 'react'
import { t } from '@/i18n/fr'
import { css, Select } from '@/ui'
import { CodeEditor } from '@/ui/CodeEditor'
import { MSG_FORMAT } from '@/utils/editor'
import { CborView } from './cbor/CborView'
import { displayPayload } from './format'
import { ProtobufView } from './protobuf/ProtobufView'

const FORMATS = Object.values(MSG_FORMAT).map(f => [f, t.formats[f]] as const)

export const FormatSelect = ({ value, onChange }: { value: MSG_FORMAT, onChange: (f: MSG_FORMAT) => void }) =>
	<Select style={{ width: 140 }} aria-label={t.messages.format} value={value} options={FORMATS} onChange={onChange} />

/** Contenu complet d'un message, d'une clé ou d'une réponse. */
export function PayloadView({ payload, subject, format }: { payload: string, subject?: string, format: MSG_FORMAT }) {
	const shown = useMemo(() => displayPayload(payload, format), [payload, format])
	if (!payload) return <p className={css.soft}>{t.payload.empty}</p>
	return (
		<>
			{shown.asText && <p className={css.note}>{t.payload.notJson}</p>}
			<div className={css.editor}>
				{format === MSG_FORMAT.CBOR ? <CborView payload={payload} subject={subject} />
					: format === MSG_FORMAT.PROTOBUF ? <ProtobufView payload={payload} subject={subject} />
						: <CodeEditor readOnly value={shown.text} language={shown.language} />}
			</div>
		</>
	)
}
