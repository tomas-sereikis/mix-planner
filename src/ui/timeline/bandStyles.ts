import type { Band } from '#domain/transitions'

/** What the lines over the timeline show: a band of the transitions, or the master tempo of the whole mix */
export type ShownBand = Band | 'tempo'

/** How each band is named and drawn; the EQ ones like their part of the waveform */
export const BAND_STYLES: Readonly<Record<ShownBand, { label: string; color: string }>> = {
  volume: { label: 'VOLUME', color: '#ffe27a' },
  low: { label: 'LOW', color: '#7ea6ff' },
  mid: { label: 'MID', color: '#ffb866' },
  high: { label: 'HIGH', color: '#ffffff' },
  tempo: { label: 'BPM', color: '#7ee0a1' },
}
