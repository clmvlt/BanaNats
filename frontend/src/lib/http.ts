/** Port de l'API locale ; doit rester identique à `serverPort` dans internal/app/app.go. */
const LOCAL_API = 'http://127.0.0.1:31412'

/** L'app de bureau et le serveur Vite ne sont pas servis par l'API : ils la visent directement. */
export const API_ROOT = import.meta.env.MODE === 'desktop' || import.meta.env.DEV
	? LOCAL_API
	: window.location.origin + window.location.pathname.replace(/\/[^/]*$/, '')

export class ApiError extends Error {
	constructor(message: string, readonly status: number) {
		super(message)
		this.name = 'ApiError'
	}
}

/** Construit un chemin en encodant chaque valeur : un nom de clé KV peut contenir `/` ou `?`. */
export function path(strings: TemplateStringsArray, ...values: (string | number)[]): string {
	return strings.reduce((out, part, i) => out + part + (i < values.length ? encodeURIComponent(values[i]) : ''), '')
}

type Method = 'GET' | 'POST' | 'DELETE'

async function send(method: Method, url: string, body?: unknown, signal?: AbortSignal): Promise<Response> {
	const isForm = body instanceof FormData
	const response = await fetch(`${API_ROOT}/api/${url}`, {
		method,
		signal,
		headers: body === undefined || isForm ? undefined : { 'Content-Type': 'application/json' },
		body: body === undefined ? undefined : isForm ? body : JSON.stringify(body),
	})
	if (!response.ok) throw new ApiError(await errorMessage(response), response.status)
	return response
}

async function errorMessage(response: Response): Promise<string> {
	const text = await response.text()
	try {
		const data: unknown = JSON.parse(text)
		if (typeof data === 'string') return data
		if (data && typeof data === 'object' && 'error' in data) return String(data.error)
	} catch { /* la réponse n'est pas du JSON */ }
	return text || `HTTP ${response.status}`
}

export async function get<T>(url: string, signal?: AbortSignal): Promise<T> {
	return (await send('GET', url, undefined, signal)).json() as Promise<T>
}
export async function getBlob(url: string): Promise<Blob> {
	return (await send('GET', url)).blob()
}
export async function post<T>(url: string, body: unknown = {}): Promise<T> {
	return (await send('POST', url, body)).json() as Promise<T>
}
/** Pour les routes qui ne renvoient aucun contenu JSON. */
export async function postVoid(url: string, body: unknown = {}): Promise<void> {
	await send('POST', url, body)
}
export async function del(url: string): Promise<void> {
	await send('DELETE', url)
}
