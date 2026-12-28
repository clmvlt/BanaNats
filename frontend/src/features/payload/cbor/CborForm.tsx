import { CSSProperties, FunctionComponent, useEffect, useMemo, useRef, useState } from "react"
import { useCddlSchema } from "../hooks/useCddlSchema"
import { t } from "@/i18n/fr"
import { CodeEditor } from "@/ui/CodeEditor"
import { validateCborPayload } from "@/utils/cbor"
import { deriveShape } from "@/utils/cbor/shape"
import { CborValue, fromNotation, markedFields, toNotation, toPayloadOfValue } from "@/utils/cbor/value"
import { SchemaBar, SchemaHeader } from "../SchemaBar"
import { styles } from "../styles"
import FieldView from "./fields/FieldView"

interface Props {
  /** the payload being written, as CBOR diagnostic notation */
  text?: string
  subject?: string
  style?: CSSProperties
  onChange?: (text: string) => void
}

/** Send editor: CDDL fields when a type is selected, otherwise diagnostic notation. */
const CborForm: FunctionComponent<Props> = ({ text, subject, style, onChange }) => {
  const {
    schemas,
    selectedSchemaId,
    selectedRule,
    isLoadingSchemas,
    showSchemaControls,
    availableRules,
    selectedSchema,
    setSelectedSchemaId,
    setSelectedRule,
    setShowSchemaControls,
    refreshSchemas,
  } = useCddlSchema(undefined, subject)

  const [asText, setAsText] = useState(false)
  const [value, setValue] = useState<CborValue | null>(null)
  /** why the text could not be read into the fields; null while the text is fine */
  const [importError, setImportError] = useState<string | null>(null)
  /** what the form last wrote, to tell its own text apart from text set elsewhere */
  const written = useRef<string>(null)

  const shape = useMemo(
    () => selectedSchema?.content && selectedRule ? deriveShape(selectedSchema.content, selectedRule) : undefined,
    [selectedSchema?.content, selectedRule],
  )
  const field = shape?.field

  /** Read notation into the fields. Bad text is reported, never silently emptied. */
  const takeText = (notation: string): boolean => {
    if (!field) return false
    const { value: next, error } = fromNotation(field, notation)
    if (error) {
      setImportError(error)
      return false
    }
    setImportError(null)
    setValue(next)
    return true
  }

  // the fields start from whatever the card already holds, whether that came
  // from the text editor, from another card, or from a message being edited
  useEffect(() => {
    if (!field) return
    if (text == written.current) return
    const { value: next, error } = fromNotation(field, text ?? "")
    setValue(next)
    setImportError(error ?? null)
  }, [field, text])

  const check = useMemo(() => {
    if (!field || !value || !selectedSchema) return null
    const { payload, errors } = toPayloadOfValue(field, value)
    if (errors.length > 0) return { errors, valid: false, size: 0 }
    const verdict = validateCborPayload(payload ?? "", selectedSchema, selectedRule)
    return { errors: [], valid: verdict.valid, size: payload?.length ?? 0, mismatch: verdict.errors[0] }
  }, [field, value, selectedSchema, selectedRule])

  const wrong = useMemo(() => markedFields(check?.errors ?? []), [check])

  const handleChange = (next: CborValue) => {
    setValue(next)
    setImportError(null)
    // a payload that cannot be written yet is no payload: the card must not
    // keep the last complete one and send that instead
    written.current = field ? toNotation(field, next).text ?? "" : ""
    onChange?.(written.current)
  }

  const handleText = (notation: string) => {
    written.current = notation
    setImportError(null)
    onChange?.(notation ?? "")
  }

  const handleSwap = (next: boolean) => {
    // coming back from the text editor, the fields take up what was written there.
    // if the text cannot be read, stay on Text so the work is not thrown away
    if (!next && field && !takeText(text ?? "")) return
    if (next) setImportError(null)
    setAsText(next)
  }

  const hasSelection = !!(selectedSchemaId && selectedRule)
  const showFields = !!field && !asText
  const choosing = showSchemaControls || !hasSelection

  return (
    <div style={{ ...style, ...styles.container }}>
      {hasSelection && !choosing
        ? <SchemaHeader schema={selectedSchema?.name ?? ""} type={selectedRule} onChange={() => setShowSchemaControls(true)} />
        : (
          <SchemaBar extension=".cddl"
            schemas={schemas}
            schemaId={selectedSchemaId}
            types={availableRules}
            type={selectedRule}
            loading={isLoadingSchemas}
            onSchema={setSelectedSchemaId}
            onType={rule => {
              setSelectedRule(rule)
              if (rule) setShowSchemaControls(false)
            }}
            onReload={() => void refreshSchemas()}
          />
        )}

      {field && (
        <div style={styles.viewSwitch}>
          <div style={styles.segmented}>
            {[false, true].map(text => (
              <button key={String(text)} type="button" aria-pressed={asText == text}
                style={{ ...styles.segment, ...(asText == text ? styles.segmentOn : {}) }}
                onClick={() => handleSwap(text)}
              >
                {text ? t.payload.text : t.payload.fields}
              </button>
            ))}
          </div>
        </div>
      )}

      {shape?.error && <div style={styles.errorContainer}>{shape.error}</div>}
      {importError && (
        <div style={styles.errorContainer}> {t.payload.importFailed(importError)} </div>
      )}

      {showFields ? (
        <div style={styles.form}>
          {value && (
            <FieldView
              field={field}
              value={value}
              errors={wrong}
              onChange={handleChange}
            />
          )}
        </div>
      ) : (
        <div style={styles.dataDisplay}>
          <CodeEditor language="json" value={text ?? ""} onChange={handleText} />
        </div>
      )}

      <div style={styles.formFooter}>{statusOf()}</div>
    </div>
  )

  function statusOf() {
    if (!showFields) {
      if (importError) return <span style={styles.statusWrong}>{t.payload.fixText}</span>
      return (
        <span style={styles.statusQuiet}>
          {hasSelection
            ? t.payload.checkedAgainst(selectedRule)
            : t.payload.cborExample}
        </span>
      )
    }
    if (importError) return <span style={styles.statusWrong}>{importError}</span>
    if (!check) return null

    const invalid = check.errors.filter(error => error.kind == "invalid")
    if (invalid.length > 0) return <span style={styles.statusWrong}>{invalid[0].message}</span>

    const missing = check.errors.map(error => nameOf(error.path))
    if (missing.length > 0) {
      return <span style={styles.statusQuiet}>{t.payload.waitingFor(listOf(missing))}</span>
    }
    if (!check.valid) return <span style={styles.statusWrong}>{check.mismatch}</span>

    return <span style={styles.statusReady}>{t.payload.ready(check.size, selectedRule)}</span>
  }
}

export default CborForm

function nameOf(path: string): string {
  const last = path.split(".").pop()
  return !last || last == "$" ? t.payload.aValue : last
}

/** "a", "a and b", or "a, b and N more" */
function listOf(names: string[]): string {
  const said = [...new Set(names)]
  if (said.length == 1) return said[0]
  if (said.length == 2) return t.payload.and(said[0], said[1])
  return t.payload.more(said[0], said[1], said.length - 2)
}
