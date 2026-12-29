import { DiffEditor, Editor } from '@monaco-editor/react'
import { useResolvedTheme } from '@/lib/prefs'

const options = {
	minimap: { enabled: false },
	scrollBeyondLastLine: false,
	automaticLayout: true,
	fontSize: 13,
	wordWrap: 'on',
	stickyScroll: { enabled: false },
	fixedOverflowWidgets: true,
	scrollbar: { verticalScrollbarSize: 16, horizontalScrollbarSize: 16, useShadows: false },
} as const

export function CodeEditor({ value, language = 'plaintext', readOnly, onChange }: { value: string, language?: string, readOnly?: boolean, onChange?: (v: string) => void }) {
	return <Editor height="100%" theme={`bananats-${useResolvedTheme()}`} language={language} value={value} loading=""
		options={{ ...options, readOnly, domReadOnly: readOnly }} onChange={v => onChange?.(v ?? '')} />
}

export function CodeDiff({ before, after, language }: { before: string, after: string, language?: string }) {
	return <DiffEditor height="100%" theme={`bananats-${useResolvedTheme()}`} language={language} original={before} modified={after} loading=""
		options={{ ...options, readOnly: true, renderSideBySide: false }} />
}
