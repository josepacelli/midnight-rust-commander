import { Download, Languages, Moon, Sun } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { Lang } from './i18n'
import { ScrollUi } from './ScrollUi'

const REPO = 'https://github.com/josepacelli/midnight-rust-commander'
const RELEASES = `${REPO}/releases/latest`
type Os = 'mac' | 'linux' | 'windows' | 'other'

/** Sistema do visitante; celulares e desconhecidos caem em `other` (botão genérico). */
function detectOs(): Os {
  const nav = navigator as Navigator & { userAgentData?: { platform?: string } }
  const ua = nav.userAgent
  if (/android|iphone|ipad|ipod/i.test(ua)) return 'other'
  const p = `${nav.userAgentData?.platform ?? ''} ${nav.platform ?? ''} ${ua}`
  if (/win/i.test(p) && !/darwin/i.test(p)) return 'windows'
  if (/mac/i.test(p)) return 'mac'
  if (/linux|x11|cros/i.test(p)) return 'linux'
  return 'other'
}

const img = (name: string) => `${import.meta.env.BASE_URL}screenshots/${name}`

/** O lucide-react removeu os ícones de marca; esta é a marca oficial do GitHub. */
function Github({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="currentColor" aria-hidden>
      <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z" />
    </svg>
  )
}

/** Reflexo especular do vidro: acompanha o ponteiro sobre qualquer `.glass`. */
function useGlassPointer() {
  useEffect(() => {
    const move = (e: PointerEvent) => {
      const el = (e.target as HTMLElement).closest<HTMLElement>('.glass')
      if (!el) return
      const r = el.getBoundingClientRect()
      el.style.setProperty('--mx', `${((e.clientX - r.left) / r.width) * 100}%`)
      el.style.setProperty('--my', `${((e.clientY - r.top) / r.height) * 100}%`)
    }
    document.addEventListener('pointermove', move, { passive: true })
    return () => document.removeEventListener('pointermove', move)
  }, [])
}

function useTheme() {
  const [dark, setDark] = useState(() => {
    const saved = localStorage.getItem('theme')
    return saved ? saved === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches
  })
  useEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
    localStorage.setItem('theme', dark ? 'dark' : 'light')
  }, [dark])
  return [dark, () => setDark((d) => !d)] as const
}

function Header({ dark, toggleTheme }: { dark: boolean; toggleTheme: () => void }) {
  const { t, i18n } = useTranslation()
  const other: Lang = i18n.language === 'pt' ? 'en' : 'pt'
  const links = [
    ['how', t('nav.how')],
    ['shots', t('nav.shots')],
    ['features', t('nav.features')],
    ['compare', t('nav.compare')],
    ['install', t('nav.install')],
  ] as const
  const iconBtn = 'glass inline-flex size-9 items-center justify-center rounded-full text-white'
  return (
    <header className="fixed inset-x-0 top-3 z-30 px-3">
      <div className="glass mx-auto flex h-14 max-w-5xl items-center justify-between gap-4 rounded-full pr-2 pl-5 text-white">
        <a href="#" className="font-heading text-[0.95rem] font-bold tracking-tight">Midnight Rust Commander</a>
        <nav className="hidden gap-5 text-sm font-medium md:flex">
          {links.map(([id, label]) => (
            <a key={id} href={`#${id}`} className="opacity-85 transition-opacity hover:opacity-100">{label}</a>
          ))}
        </nav>
        <div className="flex items-center gap-1.5">
          <button className={`${iconBtn} w-auto gap-1.5 px-3 text-xs font-semibold uppercase`} onClick={() => void i18n.changeLanguage(other)} aria-label={t('nav.lang')}>
            <Languages size={15} aria-hidden /> {other}
          </button>
          <button className={iconBtn} onClick={toggleTheme} aria-label={t('nav.theme')}>
            {dark ? <Sun size={16} aria-hidden /> : <Moon size={16} aria-hidden />}
          </button>
          <a className={iconBtn} href={REPO} aria-label={t('nav.github')}><Github size={16} /></a>
        </div>
      </div>
    </header>
  )
}

function Hero({ dark }: { dark: boolean }) {
  const { t } = useTranslation()
  const os = useMemo(detectOs, [])
  return (
    <section className="relative overflow-hidden px-4 pt-36 pb-32 text-white">
      <div aria-hidden className="absolute inset-0 -z-10 bg-[radial-gradient(60%_50%_at_85%_20%,rgba(124,192,255,0.55),transparent_70%),radial-gradient(50%_60%_at_10%_70%,rgba(58,123,255,0.5),transparent_70%),linear-gradient(180deg,#2458d6_0%,#152f86_62%,var(--background)_100%)]" />
      <div className="mx-auto max-w-5xl text-center">
        <h1 className="rise mx-auto max-w-3xl text-[clamp(2.4rem,6.5vw,4.6rem)] leading-[1.02] font-extrabold tracking-[-0.035em]">{t('hero.title')}</h1>
        <p className="rise rise-2 mx-auto mt-6 max-w-2xl text-lg text-white/90">{t('hero.sub')}</p>
        <div className="rise rise-3 mt-8 flex flex-wrap justify-center gap-3">
          <a className="inline-flex items-center gap-2 rounded-full bg-white px-6 py-3 font-semibold text-[#0e1526] shadow-[0_10px_30px_-10px_rgba(5,10,30,0.7)] transition-transform hover:-translate-y-0.5" href="#install"><Download size={18} aria-hidden />{t(`hero.download.${os}`)}</a>
          <a className="inline-flex items-center gap-2 rounded-full px-6 py-3 font-semibold text-white/90 underline-offset-4 hover:underline" href={REPO}><Github size={18} />{t('hero.source')}</a>
        </div>
      </div>
      <figure className="rise rise-3 relative mx-auto mt-14 max-w-5xl">
        <img src={img(dark ? 'modern-dark.png' : 'panels.png')} alt={t('hero.alt', { theme: t(dark ? 'shots.modern-dark.label' : 'shots.panels.label') })} width={1280} height={800} className="w-full rounded-[22px] border border-white/25 shadow-[0_40px_90px_-30px_rgba(5,10,30,0.8)]" />
        <span className="glass absolute -bottom-5 left-[5%] rounded-full px-5 py-2.5 text-sm font-semibold">{t('hero.platforms')}</span>
        <span className="glass absolute top-[10%] -right-2 hidden rounded-full px-4 py-2 text-sm font-semibold sm:block">{t('hero.badge')}</span>
      </figure>
    </section>
  )
}

function Heading({ title, lead }: { title: string; lead?: string }) {
  return (
    <div className="mb-10 max-w-2xl">
      <h2 className="text-[clamp(1.8rem,4vw,2.8rem)] font-bold tracking-[-0.025em]">{title}</h2>
      {lead && <p className="mt-3 text-muted-foreground">{lead}</p>}
    </div>
  )
}

/** Linhas com filete: termo à esquerda, descrição à direita. Evita grade de cartões iguais. */
function Rows({ items }: { items: { t: string; d: string }[] }) {
  return (
    <dl className="divide-y divide-border border-y border-border">
      {items.map((it) => (
        <div key={it.t} className="grid gap-1 py-5 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] md:gap-10">
          <dt className="font-heading text-lg font-semibold">{it.t}</dt>
          <dd className="text-muted-foreground">{it.d}</dd>
        </div>
      ))}
    </dl>
  )
}

const ASSET_KEYS = ['-arm64.pkg', '-intel.pkg', '_amd64.deb', '_arm64.deb',
  'windows-x64.msi', 'windows-arm64.msi', 'windows-x64.zip', 'windows-arm64.zip']

const macPkg = '~/Downloads/Midnight-Rust-Commander-1.0.0-arm64.pkg'
const removeQuarantine = `xattr -d com.apple.quarantine ${macPkg}`
const openInstaller = `open ${macPkg}`

/** Links diretos da última release; sem rede, os botões levam à página de releases. */
function useLatestAssets() {
  const [assets, setAssets] = useState<Record<string, string>>({})
  useEffect(() => {
    fetch('https://api.github.com/repos/josepacelli/midnight-rust-commander/releases/latest')
      .then((r) => (r.ok ? r.json() : Promise.reject()))
      .then((rel: { assets: { name: string; browser_download_url: string }[] }) => {
        const out: Record<string, string> = {}
        for (const k of ASSET_KEYS) {
          const a = rel.assets.find((x) => x.name.replace(/(windows-(?:x64|arm64))-.+\.(msi|zip)$/, '$1.$2').endsWith(k))
          if (a) out[k] = a.browser_download_url
        }
        setAssets(out)
      })
      .catch(() => {})
  }, [])
  return assets
}

const screenshots = ['modern-dark', 'panels', 'native', 'classic', 'dark', 'light', 'places', 'archive', 'drag', 'menu']

function Screenshots() {
  const { t } = useTranslation()
  const [selected, setSelected] = useState(screenshots[0])
  const src = img(`${selected}.png`)
  return (
    <section id="shots" className="py-8">
      <Heading title={t('shots.title')} lead={t('shots.lead')} />
      <div className="mb-4 flex flex-wrap gap-2">
        {screenshots.map((name) => (
          <button key={name} type="button" aria-pressed={selected === name} onClick={() => setSelected(name)}
            className="min-h-11 cursor-pointer rounded-full border border-border px-4 text-sm font-semibold hover:border-accent aria-pressed:bg-accent aria-pressed:text-accent-foreground">
            {t(`shots.${name}.label`)}
          </button>
        ))}
      </div>
      <figure>
        <a href={src} className="block cursor-zoom-in" aria-label={t('shots.zoom', { name: t(`shots.${selected}.label`) })}>
          <img src={src} alt={t(`shots.${selected}.label`)} loading="lazy" width={1280} height={800} className="w-full rounded-2xl border border-border" />
        </a>
        <figcaption aria-live="polite" className="mt-3 text-muted-foreground">{t(`shots.${selected}.caption`)}</figcaption>
      </figure>
    </section>
  )
}

function Sections() {
  const { t } = useTranslation()
  const assets = useLatestAssets()
  const steps = t('how.steps', { returnObjects: true }) as { t: string; d: string }[]
  const feats = t('features.items', { returnObjects: true }) as { t: string; d: string }[]
  const cols = t('compare.cols', { returnObjects: true }) as string[]
  const rows = t('compare.rows', { returnObjects: true }) as string[][]
  return (
    <main className="mx-auto max-w-5xl px-4">
      <section id="how" className="py-20">
        <Heading title={t('how.title')} lead={t('how.lead')} />
        <Rows items={steps} />
      </section>

      <Screenshots />

      <section id="features" className="py-20">
        <Heading title={t('features.title')} />
        <Rows items={feats} />
      </section>

      <section id="compare" className="py-8">
        <Heading title={t('compare.title')} lead={t('compare.lead')} />
        <div className="overflow-x-auto rounded-2xl border border-border bg-card">
          <table className="w-full min-w-[560px] border-collapse text-left text-[0.95rem]">
            <thead>
              <tr className="border-b border-border text-muted-foreground">
                <th scope="col" className="p-4"><span className="sr-only">—</span></th>
                {cols.map((c, i) => (
                  <th key={c} scope="col" className={`p-4 font-semibold ${i === 0 ? 'text-accent' : ''}`}>{c}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map(([label, ...cells]) => (
                <tr key={label} className="border-b border-border last:border-0">
                  <th scope="row" className="p-4 font-medium">{label}</th>
                  {cells.map((c, i) => <td key={i} className={`p-4 ${i === 0 ? 'font-semibold' : 'text-muted-foreground'}`}>{c}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section id="install" className="py-20">
        <Heading title={t('install.title')} lead={t('install.lead')} />
        <div className="grid gap-6 md:grid-cols-3">
          {([
            ['mac', [['.pkg Apple Silicon', '-arm64.pkg'], ['.pkg Intel', '-intel.pkg']]],
            ['linux', [['.deb amd64', '_amd64.deb'], ['.deb arm64', '_arm64.deb']]],
            ['windows', [['.msi x64', 'windows-x64.msi'], ['.msi arm64', 'windows-arm64.msi'],
              ['.zip x64', 'windows-x64.zip'], ['.zip arm64', 'windows-arm64.zip']]],
          ] as [string, [string, string][]][]).map(([os, files]) => (
            <div key={os} className="glass min-w-0 rounded-2xl p-6">
              <h3 className="font-heading text-xl font-semibold">{t(`install.${os}`)}</h3>
              <p className="mt-2 text-muted-foreground">{t(`install.${os}D`)}</p>
              <div className="mt-5 flex flex-wrap gap-3">
                {files.map(([label, key]) => (
                  <a key={label} href={assets[key] ?? RELEASES} className="inline-flex items-center gap-2 rounded-full bg-accent px-5 py-2.5 font-semibold text-accent-foreground transition-transform hover:-translate-y-0.5"><Download size={16} aria-hidden />{label}</a>
                ))}
              </div>
            </div>
          ))}
        </div>
        <details className="mt-6 rounded-2xl border border-border bg-card p-5">
          <summary className="cursor-pointer font-semibold">{t('install.macHelp')}</summary>
          <p className="mt-4 font-medium">{t('install.macTrust')}</p>
          <p className="mt-3">{t('install.macSettings')}</p>
          <p className="mt-3">{t('install.macTerminal')}</p>
          <ol className="list-decimal pl-5">
            {[
              [t('install.macRemove'), removeQuarantine],
              [t('install.macCheck'), `xattr -l ${macPkg}`],
              [t('install.macOpen'), openInstaller],
            ].map(([label, command]) => (
              <li key={command} className="mt-4">{label}
                <pre className="mt-2 overflow-x-auto text-sm"><code>{command}</code></pre>
              </li>
            ))}
          </ol>
          <p className="mt-5 font-semibold">{t('install.macCombined')}</p>
          <pre className="mt-2 overflow-x-auto text-sm"><code>{`${removeQuarantine} && \\\n${openInstaller}`}</code></pre>
        </details>
        <div className="mt-10 min-w-0">
          <h3 className="font-heading text-xl font-semibold">{t('install.source')}</h3>
          <p className="mt-2 text-muted-foreground">{t('install.sourceD')}</p>
          <pre className="mt-4 overflow-x-auto rounded-2xl border border-border bg-card p-4 text-sm leading-relaxed"><code>{`git clone ${REPO}.git
cd midnight-rust-commander
cargo run --release`}</code></pre>
          <p className="mt-4 text-sm text-muted-foreground">{t('install.args')}</p>
          <pre className="mt-2 overflow-x-auto rounded-2xl border border-border bg-card p-4 text-sm"><code>midnight-rust-commander ~/a ~/b</code></pre>
        </div>
      </section>
    </main>
  )
}

function Footer() {
  const { t } = useTranslation()
  return (
    <footer className="border-t border-border px-4 py-8 text-sm text-muted-foreground">
      <div className="mx-auto flex max-w-5xl flex-wrap justify-between gap-3">
        <p>{t('footer.license')} {t('footer.by')} <a className="text-accent underline-offset-4 hover:underline" href="https://github.com/josepacelli">Jose Pacelli</a>.</p>
        <a className="text-accent underline-offset-4 hover:underline" href={REPO}>{t('footer.source')}</a>
      </div>
    </footer>
  )
}

export default function App() {
  useGlassPointer()
  const [dark, toggleTheme] = useTheme()
  return (
    <>
      <ScrollUi />
      <Header dark={dark} toggleTheme={toggleTheme} />
      <Hero dark={dark} />
      <Sections />
      <Footer />
    </>
  )
}
