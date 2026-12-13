import { atom } from 'jotai'

export const orbTranscript = 'Galaxy one. System one hundred and—'
export const signalPhase = atom<
  'reading' | 'breaking' | 'collapse' | 'quiet' | null
>(null)
