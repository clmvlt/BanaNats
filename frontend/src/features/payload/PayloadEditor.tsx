import { t } from '@/i18n/fr'
import { css, Select } from '@/ui'
import { CodeEditor } from '@/ui/CodeEditor'
import { MSG_FORMAT, MSG_FORMAT_EDIT } from '@/utils/editor'
import CborForm from './cbor/CborForm'

const FORMATS = Object.values(MSG_FORMAT_EDIT).map(f => [f as unknown as MSG_FORMAT, t.formats[f]] as const)

export const isEditable = (format: MSG_FORMAT) => FORMATS.some(([f]) => f === format)

export const EditFormatSelect = ({ value, onChange }: { value: MSG_FORMAT, onChange: (f: MSG_FORMAT) => void }) =>
	<Select style={{ width: 130 }} aria-label={t.messages.format} value={value} options={FORMATS} onChange={onChange} />

/** Saisie d'un contenu ; `toPayload` traduit ensuite le texte en octets. */
export function PayloadEditor({ text, format, subject, onChange }: { text: string, format: MSG_FORMAT, subject?: string, onChange: (text: string) => void }) {
	return (
		<div className={css.editor}>
			{format === MSG_FORMAT.CBOR
				? <CborForm text={text} subject={subject} onChange={onChange} />
				: <CodeEditor value={text} language={format === MSG_FORMAT.TEXT ? 'plaintext' : format} onChange={onChange} />}
		</div>
	)
}
