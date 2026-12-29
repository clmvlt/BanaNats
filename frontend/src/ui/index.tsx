import { AlertTriangle, CheckCircle2, Copy, Search, X, type LucideIcon } from 'lucide-react'
import { Dialog as RDialog, Switch as RSwitch, Tabs as RTabs, Tooltip } from 'radix-ui'
import { Children, useCallback, useId, useState, type ComponentProps, type ReactNode } from 'react'
import { Group, Panel, Separator } from 'react-resizable-panels'
import { create } from 'zustand'
import { Banana } from '@/brand/Banana'
import { t } from '@/i18n/fr'
import { formatNumber } from '@/lib/format'
import { messageOf } from '@/lib/query'
import { cx } from './cx'
import { EnvColor, useEnv, type Color } from './env'
import { dismiss, toast, useToasts } from './toast'
import css from './ui.module.css'

export { css, cx }
export { Select } from './Select'

type ButtonProps = ComponentProps<'button'> & { variant?: 'primary' | 'danger' | 'ghost', icon?: LucideIcon, busy?: boolean }

export function Button({ variant, icon: Icon, busy, children, className, disabled, ...rest }: ButtonProps) {
	return (
		<button type="button" {...rest} disabled={disabled || busy} className={cx(css.button, variant && css[variant], className)}>
			{busy ? <Banana size={16} plain className={css.spin} /> : Icon && <Icon size={16} />}
			{children}
		</button>
	)
}

export function Tip({ text, children }: { text: ReactNode, children: ReactNode }) {
	return (
		<Tooltip.Root>
			<Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
			<Tooltip.Portal><Tooltip.Content className={css.tooltip} sideOffset={5} collisionPadding={8}>{text}</Tooltip.Content></Tooltip.Portal>
		</Tooltip.Root>
	)
}

/** `reason` explique pourquoi l'action est indisponible ; le bouton reste atteignable pour lire l'explication. */
export function IconButton({ label, icon: Icon, active, danger, reason, onClick, className, ...rest }: Omit<ComponentProps<'button'>, 'children'> & { label: string, icon: LucideIcon, active?: boolean, danger?: boolean, reason?: string }) {
	return (
		<Tip text={reason ?? label}>
			<button type="button" {...rest} aria-label={label} aria-pressed={active} aria-disabled={!!reason || undefined}
				style={reason ? { opacity: .45, cursor: 'not-allowed' } : undefined}
				className={cx(css.button, css.ghost, css.icon, active && css.on, danger && css.iconDanger, className)}
				onClick={e => { e.stopPropagation(); if (!reason) onClick?.(e) }}>
				<Icon size={16} />
			</button>
		</Tip>
	)
}

export function CopyButton({ value, label = t.common.copy }: { value: string | (() => string), label?: string }) {
	const copy = () => navigator.clipboard.writeText(typeof value === 'function' ? value() : value)
		.then(() => toast('success', t.common.copied), e => toast('error', t.common.copyFailed, messageOf(e)))
	return <IconButton icon={Copy} label={label} onClick={() => void copy()} />
}

export const Input = ({ className, ...p }: ComponentProps<'input'>) => <input spellCheck={false} autoComplete="off" {...p} className={cx(css.input, className)} />
export const Textarea = ({ className, ...p }: ComponentProps<'textarea'>) => <textarea spellCheck={false} {...p} className={cx(css.textarea, className)} />

export function SearchInput({ value, onChange, placeholder = t.common.search }: { value: string, onChange: (v: string) => void, placeholder?: string }) {
	return (
		<div className={css.search}>
			<Search size={15} />
			<Input type="search" value={value} placeholder={placeholder} aria-label={placeholder} onChange={e => onChange(e.target.value)} />
		</div>
	)
}

export function Field({ label, help, children }: { label: string, help?: string, children: ReactNode }) {
	return <label className={css.field}><span>{label}</span>{children}{help && <span className={css.help}>{help}</span>}</label>
}

export function SwitchField({ label, help, checked, disabled, onChange }: { label: string, help?: string, checked: boolean, disabled?: boolean, onChange: (v: boolean) => void }) {
	const id = useId()
	return (
		<div className={css.switchRow}>
			<RSwitch.Root id={id} className={css.switch} checked={checked} disabled={disabled} onCheckedChange={onChange}><RSwitch.Thumb /></RSwitch.Root>
			<div><label htmlFor={id}>{label}</label>{help && <span className={css.help}>{help}</span>}</div>
		</div>
	)
}

export function Badge({ tone, children }: { tone?: 'ok' | 'warn' | 'red', children: ReactNode }) {
	return <span className={css.badge} data-tone={tone}>{children}</span>
}

export function Loading() {
	const [text] = useState(() => t.common.loading[Math.floor(Math.random() * t.common.loading.length)])
	return <div className={css.state} role="status"><Banana size={52} className={css.bananaLoader} />{text}</div>
}

export function Empty({ title = t.common.empty, children, icon: Icon }: { title?: string, children?: ReactNode, icon?: LucideIcon }) {
	return <div className={css.state}>{Icon ? <Icon size={34} /> : <Banana size={44} />}<h3>{title}</h3>{children}</div>
}

export function Failure({ error, onRetry }: { error: unknown, onRetry?: () => void }) {
	return (
		<div className={css.state} role="alert">
			<AlertTriangle size={30} /><h3>{t.common.loadFailed}</h3><p>{messageOf(error)}</p>
			{onRetry && <Button onClick={onRetry}>{t.common.retry}</Button>}
		</div>
	)
}

/** Affiche l'état d'une requête, puis son résultat. */
export function Loaded<T>({ query, children }: { query: { data: T | undefined, error: unknown, refetch: () => unknown }, children: (data: T) => ReactNode }) {
	if (query.data !== undefined) return children(query.data)
	if (query.error) return <Failure error={query.error} onRetry={() => void query.refetch()} />
	return <Loading />
}

export function Header({ title, subtitle, children }: { title: string, subtitle?: ReactNode, children?: ReactNode }) {
	return <header className={css.header}><div><h1>{title}</h1>{subtitle && <p>{subtitle}</p>}</div>{children}</header>
}

export function Tabs({ tabs, value, onChange }: { tabs: { id: string, label: string, count?: number, content: ReactNode }[], value?: string, onChange?: (id: string) => void }) {
	return (
		<RTabs.Root className={css.tabPanel} {...(value ? { value, onValueChange: onChange } : { defaultValue: tabs[0].id })}>
			<RTabs.List className={css.tabs}>{tabs.map(tab => <RTabs.Trigger key={tab.id} value={tab.id}>{tab.label}{tab.count !== undefined && ` (${formatNumber(tab.count)})`}</RTabs.Trigger>)}</RTabs.List>
			{/* les panneaux restent montés : une saisie en cours survit au changement d'onglet */}
			{tabs.map(tab => <RTabs.Content key={tab.id} value={tab.id} forceMount tabIndex={-1} className={css.tabPanel}>{tab.content}</RTabs.Content>)}
		</RTabs.Root>
	)
}

/** Contenu principal et panneau de détail redimensionnable, côte à côte. */
/** Sous cette largeur, le détail passe sous la liste ; sous cette hauteur, il la remplace tant qu'il est ouvert. */
const STACKED = 620, TIGHT = 440

export function Split({ id, children, detail, detailSize = 38 }: { id: string, children: ReactNode, detail?: ReactNode, detailSize?: number }) {
	const open = Children.toArray(detail).length > 0
	// deux onglets côte à côte peuvent afficher le même écran
	const unique = `${id}-${useId()}`
	const [fit, setFit] = useState<'wide' | 'stacked' | 'tight'>('wide')
	const observe = useCallback((element: HTMLDivElement | null) => {
		if (!element) return
		const observer = new ResizeObserver(([entry]) => { 
			const { width, height } = entry.contentRect
			// une taille nulle signale un onglet masqué
			if (width && height) setFit(width >= STACKED ? 'wide' : height >= TIGHT ? 'stacked' : 'tight')
		})
		observer.observe(element)
		return () => observer.disconnect()
	}, [])
	return (
		<Group id={unique} elementRef={observe} orientation={fit === 'wide' ? 'horizontal' : 'vertical'} className={cx(css.split, open && fit === 'tight' && css.detailOnly)}>
			<Panel id={`${id}-main`} minSize="25%"><div className={css.panel}>{children}</div></Panel>
			{open && <Separator className={css.separator} aria-label={t.common.resize} />}
			{open && <Panel id={`${id}-detail`} defaultSize={`${detailSize}%`} minSize="22%"><div className={css.panel}>{detail}</div></Panel>}
		</Group>
	)
}

/** Avec `bare`, le contenu apporte son propre corps défilant et son pied. */
export function DetailPanel({ title, actions, footer, onClose, bare, children }: { bare?: boolean, title: string, actions?: ReactNode, footer?: ReactNode, onClose?: () => void, children: ReactNode }) {
	return (
		<>
			<div className={css.panelHead}><h2 title={title}>{title}</h2>{actions}{onClose && <IconButton icon={X} label={t.common.close} onClick={onClose} />}</div>
			{bare ? children : <div className={css.panelBody}>{children}</div>}
			{footer && <div className={css.panelFoot}>{footer}</div>}
		</>
	)
}

export function Dialog({ title, open, onClose, children }: { title: string, open: boolean, onClose: () => void, children: ReactNode }) {
	const env = useEnv()
	return (
		<RDialog.Root open={open} onOpenChange={o => { if (!o) onClose() }}>
			<RDialog.Portal>
				<RDialog.Overlay className={css.overlay} />
				<RDialog.Content {...env} className={css.dialog} aria-describedby={undefined}><RDialog.Title>{title}</RDialog.Title>{children}</RDialog.Content>
			</RDialog.Portal>
		</RDialog.Root>
	)
}

interface Question { title: string, body: string, action: string, typeName?: string, resolve: (ok: boolean) => void }
const useQuestion = create<{ current: Question | null }>(() => ({ current: null }))

/** Demande confirmation. Avec `typeName`, le nom doit être recopié : réservé aux pertes massives. */
export const confirm = (q: Omit<Question, 'resolve'>) => new Promise<boolean>(resolve => {
	useQuestion.getState().current?.resolve(false)
	useQuestion.setState({ current: { ...q, resolve } })
})

function ConfirmDialog({ question }: { question: Question }) {
	const [typed, setTyped] = useState('')
	const answer = (ok: boolean) => { question.resolve(ok); useQuestion.setState({ current: null }) }
	const ready = !question.typeName || typed === question.typeName
	return (
		<Dialog title={question.title} open onClose={() => answer(false)}>
			<form style={{ display: 'contents' }} onSubmit={e => { e.preventDefault(); if (ready) answer(true) }}>
				<p className={css.dialogBody}>{question.body}</p>
				{question.typeName && <Field label={t.common.typeName(question.typeName)}><Input autoFocus value={typed} onChange={e => setTyped(e.target.value)} /></Field>}
				<div className={css.actions}>
					<Button onClick={() => answer(false)}>{t.common.cancel}</Button>
					<Button type="submit" variant="primary" autoFocus={!question.typeName} disabled={!ready}>{question.action}</Button>
				</div>
			</form>
		</Dialog>
	)
}

/** À monter une seule fois : infobulles, confirmations et notifications. `color` est celle de l'onglet courant. */
export function UiRoot({ color, children }: { color?: Color, children: ReactNode }) {
	const question = useQuestion(s => s.current)
	const toasts = useToasts(s => s.items)
	return (
		<Tooltip.Provider delayDuration={350}>
			{children}
			<EnvColor value={color}>{question && <ConfirmDialog key={question.title + question.body} question={question} />}</EnvColor>
			<div className={css.toasts} role="status">
				{toasts.map(item => (
					<div key={item.id} className={css.toast} data-level={item.level}>
						{item.level === 'error' ? <AlertTriangle size={18} /> : <CheckCircle2 size={18} />}
						<div>{item.title}{item.detail && <p>{item.detail}</p>}</div>
						<IconButton icon={X} label={t.common.close} onClick={() => dismiss(item.id)} />
					</div>
				))}
			</div>
		</Tooltip.Provider>
	)
}
