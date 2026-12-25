/** The file format of a mix. Field names are kept short and must not change: people's mixes are stored with them */
export interface SavedClip {
  file: string
  title: string
  artist: string
  inP: number
  outP: number
  /** Bars of overlap */
  ov: number
  swap: number
  /** Volumes; missing or null in mixes saved by older versions */
  inFrom?: number | null
  inLevel?: number | null
  outLevel?: number | null
  outTo?: number | null
  trimmed: boolean
}
export interface SavedMix {
  tempo?: number | null
  clips: SavedClip[]
}
export interface MixDocumentFile extends SavedMix {
  id: string
  name: string
}
