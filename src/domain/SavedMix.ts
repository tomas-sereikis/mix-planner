import type { Track } from '#domain/Track'
import type { LevelName } from '#domain/transitions'

/** The file format of a mix. Field names are kept short and must not change: people's mixes are stored with them */
/** Missing or null in mixes saved by older versions */
export type SavedLevels = { [name in LevelName]?: number | null | undefined }
export interface SavedClip extends SavedLevels {
  file: string
  title: string
  artist: string
  inP: number
  outP: number
  /** Bars of overlap */
  ov: number
  swap: number
  eq?: Partial<Record<'low' | 'mid' | 'high', SavedLevels>>
  trimmed: boolean
  /** Changes of the master tempo */
  tempo?: { at: number; bpm: number }[]
}
export interface SavedMix {
  tempo?: number | null
  clips: SavedClip[]
  /** Files of the tracks marked as candidates for this mix */
  maybe?: string[]
}
export interface MixDocumentFile extends SavedMix {
  id: string
  name: string
}

/** The grid of a track before or after it was moved by hand */
export type GridState = Pick<Track, 'grid' | 'phrases' | 'confidence' | 'corrected'>
/** One step back or forward */
export interface HistoryStep {
  /** The mix as text */
  mix: string
  /** Grids belong to tracks, not to the mix, so a change of one goes along with its step */
  grid?: { file: string; before: GridState; after: GridState }
}
export interface History {
  undo: HistoryStep[]
  redo: HistoryStep[]
}
