/** La banane de BanaNats. `plain` : une seule teinte, celle du texte, pour les petites tailles. */
export function Banana({ size = 24, plain, className }: { size?: number, plain?: boolean, className?: string }) {
	const color = (value: string) => plain ? 'currentColor' : value
	return (
		<svg width={size} height={size} viewBox="0 0 64 64" className={className} aria-hidden="true">
			<path d="M43 13C44 29 33 41 12 43C5 44 4 51 10 53C35 62 62 44 54 13Z" fill={color('#ffd42a')} stroke={color('#2b2110')} strokeWidth="3" strokeLinejoin="round" />
			{!plain && <path d="M49 17C51 35 38 49 16 49" fill="none" stroke="#b98200" strokeWidth="2.5" strokeLinecap="round" />}
			<path d="M43 13L42 5Q46 2 51 4L54 13Z" fill={color('#7d5700')} stroke={color('#2b2110')} strokeWidth="3" strokeLinejoin="round" />
			{!plain && <path d="M12 43C5 44 4 51 10 53L13 53Q11 48 14 43Z" fill="#2b2110" />}
		</svg>
	)
}
