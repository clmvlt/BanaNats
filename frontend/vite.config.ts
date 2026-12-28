import react from '@vitejs/plugin-react'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

// Mode "desktop" : interface embarquée par Wails dans l'exécutable.
export default defineConfig(({ mode }) => ({
	plugins: [react()],
	base: './',
	server: { port: 5173, strictPort: true, host: '127.0.0.1' },
	build: {
		outDir: mode === 'desktop' ? 'dist-app' : 'dist',
		chunkSizeWarningLimit: 6000,
	},
	resolve: {
		alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
	},
	worker: { format: 'es' },
}))
