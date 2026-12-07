import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import en from './locales/en'
import pt from './locales/pt'

export const LANGS = ['pt', 'en'] as const
export type Lang = (typeof LANGS)[number]

function initialLang(): Lang {
  const saved = localStorage.getItem('lang')
  if (saved === 'pt' || saved === 'en') return saved
  return navigator.language.toLowerCase().startsWith('pt') ? 'pt' : 'en'
}

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, pt: { translation: pt } },
  lng: initialLang(),
  fallbackLng: 'en',
  interpolation: { escapeValue: false },
})

i18n.on('languageChanged', (lng) => {
  document.documentElement.lang = lng === 'pt' ? 'pt-BR' : 'en'
  document.title = lng === 'pt' ? 'Midnight Rust Commander — gerenciador de arquivos em Rust' : 'Midnight Rust Commander — file manager in Rust'
  localStorage.setItem('lang', lng)
})
i18n.emit('languageChanged', i18n.language)

export default i18n
