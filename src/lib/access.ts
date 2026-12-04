// Mémoire locale de la demande d'accès complet au disque (préférences d'interface,
// rien de sensible) : faut-il la proposer au lancement, et relancer l'analyse après.

const PROMPT = 'freemymac.accessPrompt'
const AUTOSCAN = 'freemymac.autoScanAfterAccess'

export const promptMode = (): 'ask' | 'never' => (localStorage.getItem(PROMPT) === 'never' ? 'never' : 'ask')
export const setPromptMode = (m: 'ask' | 'never') => localStorage.setItem(PROMPT, m)

/** Vrai si l'utilisateur est parti accorder l'accès : on analysera le disque au retour. */
export const autoScanPending = () => localStorage.getItem(AUTOSCAN) === '1'
export const setAutoScan = (on: boolean) => (on ? localStorage.setItem(AUTOSCAN, '1') : localStorage.removeItem(AUTOSCAN))
