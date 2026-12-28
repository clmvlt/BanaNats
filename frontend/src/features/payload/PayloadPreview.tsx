import { memo } from 'react'
import { useSchemas } from '@/lib/schemas'
import { css } from '@/ui'
import { resolveCbor } from '@/utils/cbor/resolve'
import { MSG_FORMAT } from '@/utils/editor'
import { previewPayload } from './format'
import { useProtobufResolution } from './hooks/useProtobufResolution'

interface Props { payload: string, subject?: string }

const oneLine = (json: string) => json.replace(/\s+/g, ' ').slice(0, 300)
const Line = ({ text, soft }: { text: string, soft?: boolean }) => <span className={soft ? `${css.mono} ${css.soft}` : css.mono}>{text}</span>

function CborLine({ payload, subject }: Props) {
	const schemas = useSchemas(s => s.cddl)
	const { decoded } = resolveCbor(payload, schemas, subject)
	return decoded.dataJson ? <Line text={oneLine(decoded.dataJson)} /> : <Line soft text={decoded.error ?? ''} />
}
export function ProtobufLine({ payload, subject }: Props) {
	const schemas = useSchemas(s => s.proto)
	const resolution = useProtobufResolution(payload, subject, schemas)
	return resolution?.decoded?.dataJson
		? <Line text={oneLine(resolution.decoded.dataJson)} />
		: <Line soft text={resolution?.decoded?.error ?? previewPayload(payload, MSG_FORMAT.HEX)} />
}

/** Aperçu d'un contenu sur une ligne de liste. */
export const PayloadPreview = memo(function PayloadPreview({ format, ...props }: Props & { format: MSG_FORMAT }) {
	if (!props.payload) return null
	if (format === MSG_FORMAT.CBOR) return <CborLine {...props} />
	if (format === MSG_FORMAT.PROTOBUF) return <ProtobufLine {...props} />
	return <Line text={previewPayload(props.payload, format)} />
})
