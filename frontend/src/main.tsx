import '@fontsource-variable/inter'
import '@fontsource/roboto-condensed/500-italic.css'
import '@fontsource/roboto-condensed/900-italic.css'
import './ui/tokens.css'
import './lib/monaco'
import { QueryClientProvider } from '@tanstack/react-query'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import { installScrollbars } from './app/scrollbar'
import { queryClient } from './lib/query'

installScrollbars()
createRoot(document.getElementById('root')!).render(
	<StrictMode><QueryClientProvider client={queryClient}><App /></QueryClientProvider></StrictMode>,
)
