import { ChevronUp } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'

const SECTIONS = ['how', 'shots', 'features', 'compare', 'install'] as const

/** Barra fina no topo que acompanha o progresso da rolagem (escala via `--progresso`). */
function ScrollProgress() {
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let raf = 0
    const update = () => {
      raf = 0
      const max = document.documentElement.scrollHeight - window.innerHeight
      const p = max > 0 ? Math.min(1, Math.max(0, (window.scrollY + 2) / max)) : 0
      ref.current?.style.setProperty('--progresso', String(p))
    }
    const schedule = () => {
      raf ||= requestAnimationFrame(update)
    }
    update()
    window.addEventListener('scroll', schedule, { passive: true })
    window.addEventListener('resize', schedule)
    const ro = new ResizeObserver(schedule)
    ro.observe(document.body)
    return () => {
      ro.disconnect()
      cancelAnimationFrame(raf)
      window.removeEventListener('scroll', schedule)
      window.removeEventListener('resize', schedule)
    }
  }, [])
  return <div ref={ref} className="barra-progresso" aria-hidden="true" />
}

/** Botão que aparece depois de rolar e volta ao topo. */
function BackToTop() {
  const { t } = useTranslation()
  const [visible, setVisible] = useState(false)
  useEffect(() => {
    const onScroll = () => setVisible(window.scrollY > 700)
    onScroll()
    window.addEventListener('scroll', onScroll, { passive: true })
    return () => window.removeEventListener('scroll', onScroll)
  }, [])
  return (
    <button type="button" className={`voltar-topo glass ${visible ? 'voltar-topo--visivel' : ''}`} aria-label={t('nav.top')} onClick={() => window.scrollTo({ top: 0 })}>
      <ChevronUp size={22} aria-hidden />
    </button>
  )
}

/** Seção visível na faixa central da tela. */
function useActiveSection(ids: readonly string[]) {
  const [active, setActive] = useState('')
  useEffect(() => {
    if (typeof IntersectionObserver === 'undefined') return
    const io = new IntersectionObserver(
      (entries) => {
        const hit = entries.find((e) => e.isIntersecting)
        if (hit) setActive(hit.target.id)
      },
      { rootMargin: '-25% 0px -60% 0px' },
    )
    ids.forEach((id) => {
      const el = document.getElementById(id)
      if (el) io.observe(el)
    })
    return () => io.disconnect()
  }, [ids])
  return active
}

/** Pontos de navegação fixos à direita, com rótulo ao passar o mouse. */
function SectionDots() {
  const { t } = useTranslation()
  const active = useActiveSection(SECTIONS)
  return (
    <nav className="pontos" aria-label={t('nav.sections')}>
      <ul>
        {SECTIONS.map((id) => (
          <li key={id}>
            <a href={`#${id}`} aria-label={t(`nav.${id}`)} aria-current={active === id ? 'location' : undefined}>
              <span className="pontos__rotulo">{t(`nav.${id}`)}</span>
              <span className="pontos__ponto" aria-hidden="true" />
            </a>
          </li>
        ))}
      </ul>
    </nav>
  )
}

export function ScrollUi() {
  return (
    <>
      <ScrollProgress />
      <SectionDots />
      <BackToTop />
    </>
  )
}
