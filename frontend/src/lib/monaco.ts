import { loader } from '@monaco-editor/react'
import * as monaco from 'monaco-editor'
import EditorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker'
import JsonWorker from 'monaco-editor/esm/vs/language/json/json.worker?worker'

// Monaco est embarqué : l'app doit fonctionner sans accès à internet.
self.MonacoEnvironment = { getWorker: (_, label) => label === 'json' ? new JsonWorker() : new EditorWorker() }

monaco.editor.defineTheme('bananats-light', {
	base: 'vs', inherit: true, rules: [],
	colors: { 'editor.background': '#ffffff', 'editorLineNumber.foreground': '#a39a82' },
})
monaco.editor.defineTheme('bananats-dark', {
	base: 'vs-dark', inherit: true, rules: [],
	colors: { 'editor.background': '#1e1c16', 'editorLineNumber.foreground': '#7d745e' },
})
loader.config({ monaco })
