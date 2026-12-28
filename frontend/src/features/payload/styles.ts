import { CSSProperties } from "react"

export const styles = {
  container: {
    display: "flex",
    flexDirection: "column",
    height: "100%",
    backgroundColor: "var(--bg)",
  } as CSSProperties,

  schemaHeader: {
    padding: "6px 12px",
    borderBottom: "1px solid var(--border)",
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    backgroundColor: "var(--bg-soft)",
  } as CSSProperties,

  schemaText: {
    fontFamily: "var(--mono)",
    fontSize: "12px",
    color: "var(--fg)",
  } as CSSProperties,

  controls: {
    padding: "8px 12px",
    borderBottom: "1px solid var(--border)",
    backgroundColor: "var(--bg-soft)",
    display: "flex",
    flexDirection: "column",
    gap: "8px",
  } as CSSProperties,

  controlsCompact: {
    padding: "6px 12px",
    borderBottom: "1px solid var(--border)",
    backgroundColor: "var(--bg-soft)",
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    gap: "6px",
  } as CSSProperties,

  controlGroup: {
    display: "flex",
    alignItems: "center",
    gap: "8px",
  } as CSSProperties,

  controlLabel: {
    color: "var(--fg)",
    fontSize: "12px",
    minWidth: "80px",
  } as CSSProperties,

  statusMessage: {
    fontSize: "12px",
    fontStyle: "italic",
    color: "var(--fg-soft)",
  } as CSSProperties,

  errorContainer: {
    color: "var(--danger)",
    padding: "8px 12px",
    backgroundColor: "var(--danger-soft)",
    margin: "8px 12px",
    borderRadius: "4px",
    border: "1px solid var(--danger)",
    fontSize: "12px",
  } as CSSProperties,

  debugInfo: {
    marginTop: "8px",
    fontSize: "12px",
    color: "var(--fg-soft)",
  } as CSSProperties,

  placeholder: {
    padding: "20px",
    textAlign: "center",
    color: "var(--fg-soft)",
    fontStyle: "italic",
    fontSize: "13px",
  } as CSSProperties,

  fallbackContainer: {
    display: "flex",
    flexDirection: "column",
    backgroundColor: "var(--bg)",
  } as CSSProperties,

  dataDisplay: {
    flex: 1,
    minHeight: 0,
    display: "flex",
    flexDirection: "column",
    backgroundColor: "var(--bg)",
  } as CSSProperties,

  buttonSmall: {
    padding: "3px 8px",
    fontSize: "12px",
    cursor: "pointer",
    backgroundColor: "var(--bg)",
    color: "var(--fg)",
    border: "1px solid var(--border-strong)",
    borderRadius: "3px",
  } as CSSProperties,

  noSchemasMessage: {
    color: "var(--fg-soft)",
    fontStyle: "italic",
    fontSize: "12px",
  } as CSSProperties,

  validBadge: {
    fontSize: "12px",
    color: "var(--ok)",
    marginLeft: "8px",
  } as CSSProperties,

  //#region form fields

  form: {
    flex: 1,
    overflowY: "auto",
    padding: "10px 12px",
    display: "flex",
    flexDirection: "column",
    gap: "2px",
  } as CSSProperties,

  headerButton: {
    fontFamily: "var(--mono)",
    fontSize: "12px",
    color: "var(--fg)",
    backgroundColor: "transparent",
    border: "1px solid transparent",
    borderRadius: "3px",
    padding: "2px 6px",
    cursor: "pointer",
  } as CSSProperties,

  segmented: {
    display: "flex",
    border: "1px solid var(--border-strong)",
    borderRadius: "4px",
    overflow: "hidden",
  } as CSSProperties,

  segment: {
    padding: "2px 10px",
    fontSize: "12px",
    color: "var(--fg-soft)",
    backgroundColor: "transparent",
    border: "none",
    cursor: "pointer",
  } as CSSProperties,

  segmentOn: {
    color: "var(--on-brand)",
    backgroundColor: "var(--brand)",
    cursor: "default",
  } as CSSProperties,

  statusQuiet: {
    fontSize: "12px",
    color: "var(--fg-soft)",
  } as CSSProperties,

  statusReady: {
    fontSize: "12px",
    color: "var(--ok)",
  } as CSSProperties,

  statusWrong: {
    fontSize: "12px",
    color: "var(--danger)",
  } as CSSProperties,

  viewSwitch: {
    borderBottom: "1px solid var(--border)",
    backgroundColor: "var(--bg-soft)",
    padding: "5px 12px",
    display: "flex",
    gap: "6px",
  } as CSSProperties,

  formFooter: {
    borderTop: "1px solid var(--border)",
    backgroundColor: "var(--bg-soft)",
    padding: "6px 12px",
    display: "flex",
    alignItems: "center",
    gap: "8px",
    fontSize: "12px",
    color: "var(--fg-soft)",
  } as CSSProperties,

  field: {
    display: "flex",
    flexDirection: "column",
    gap: "2px",
    padding: "3px 0",
  } as CSSProperties,

  fieldLabel: {
    fontSize: "12px",
    color: "var(--fg)",
    minWidth: "96px",
  } as CSSProperties,

  fieldType: {
    fontFamily: "var(--mono)",
    fontSize: "12px",
    color: "var(--fg-soft)",
  } as CSSProperties,

  fieldHint: {
    fontSize: "12px",
    lineHeight: "14px",
    minHeight: "14px",
    color: "var(--fg-soft)",
    fontStyle: "italic",
  } as CSSProperties,

  fieldError: {
    fontSize: "12px",
    lineHeight: "14px",
    minHeight: "14px",
    color: "var(--danger)",
  } as CSSProperties,

  input: {
    flex: 1,
    minWidth: 0,
    padding: "4px 8px",
    fontSize: "12px",
    fontFamily: "inherit",
    backgroundColor: "var(--bg)",
    color: "var(--fg)",
    border: "1px solid var(--border-strong)",
    borderRadius: "3px",
  } as CSSProperties,

  inputInvalid: {
    borderColor: "var(--danger)",
  } as CSSProperties,

  notationInput: {
    fontFamily: "var(--mono)",
    resize: "vertical",
    minHeight: "44px",
  } as CSSProperties,

  fixedValue: {
    fontFamily: "var(--mono)",
    fontSize: "12px",
    color: "var(--fg-soft)",
  } as CSSProperties,

  readValue: {
    fontFamily: "var(--mono)",
    fontSize: "12px",
    color: "var(--fg)",
    wordBreak: "break-all",
  } as CSSProperties,

  rootMembers: {
    display: "flex",
    flexDirection: "column",
    gap: "2px",
  } as CSSProperties,

  nested: {
    borderLeft: "1px solid var(--border)",
    marginLeft: "4px",
    paddingLeft: "10px",
    display: "flex",
    flexDirection: "column",
  } as CSSProperties,

  row: {
    display: "flex",
    alignItems: "center",
    gap: "6px",
  } as CSSProperties,

  chip: {
    padding: "2px 7px",
    fontSize: "12px",
    color: "var(--fg-soft)",
    backgroundColor: "transparent",
    border: "1px dashed var(--border-strong)",
    borderRadius: "10px",
    cursor: "pointer",
  } as CSSProperties,

  chipRow: {
    display: "flex",
    flexWrap: "wrap",
    gap: "4px",
    padding: "3px 0",
  } as CSSProperties,

  iconButton: {
    padding: "0 5px",
    fontSize: "12px",
    lineHeight: "18px",
    color: "var(--fg-soft)",
    backgroundColor: "transparent",
    border: "1px solid transparent",
    borderRadius: "3px",
    cursor: "pointer",
  } as CSSProperties,

  advanced: {
    display: "flex",
    flexDirection: "column",
    gap: "4px",
    padding: "5px 8px",
    margin: "2px 0",
    fontSize: "12px",
    color: "var(--fg-soft)",
    backgroundColor: "var(--bg-soft)",
    border: "1px solid var(--border)",
    borderRadius: "3px",
  } as CSSProperties,

  //#endregion
}
