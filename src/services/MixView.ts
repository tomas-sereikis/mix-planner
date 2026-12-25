import type { KeyMode } from '#domain/keys'
import type { SortBy } from '#domain/TrackSearch'

/** What the library list is narrowed to */
export interface FilterState {
  all: boolean
  keyNumber: number
  keyMode: KeyMode
  tolerance: number | null
  maybeOnly: boolean
  text: string
  year: string
  added: string
  folders: string[]
}
/** How a mix was last looked at, to be found the same when it is opened again. Not a part of the mix: undo leaves it alone */
export interface MixView {
  scale: number
  scroll: number
  head: number
  selected: number
  band: string
  sort: SortBy
  filters: FilterState
}
