/** A track of the library as the backend describes it */
export interface Track {
  readonly file: string
  title: string
  artist: string
  bpm: number | null
  /** Open Key, e.g. "8m"; empty when unknown */
  key: string
  /** Seconds */
  len: number
  /** Second of a downbeat */
  grid: number | null
  stars: number
  plays: number
  year: number | null
  /** Unix seconds */
  added: number
  folder: string
  /** Never to be offered again */
  hidden: boolean
  /** Its tempo or key was not known to Traktor, so this app worked it out */
  measured?: boolean
  /** Seconds of the 32-beat lines, once analysed */
  phrases?: number[]
  /** 0..1: how sure the analysis is about the 32s */
  confidence?: number
  /** The grid was moved by hand */
  corrected?: boolean
  /** Why the analysis failed */
  failed?: string
}

/** Only a track with a known tempo can be laid on the timeline */
export type PlayableTrack = Track & { bpm: number }
export const isPlayable = (track: Track | undefined): track is PlayableTrack => !!track?.bpm
