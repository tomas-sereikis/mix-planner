import type { Band } from '#domain/transitions'

/** How each band is named and drawn; the EQ ones like their part of the waveform */
export const BAND_STYLES: Readonly<Record<Band, { label: string; color: string }>> = {
  volume: { label: 'VOLUME', color: '#ffe27a' },
  low: { label: 'LOW', color: '#7ea6ff' },
  mid: { label: 'MID', color: '#ffb866' },
  high: { label: 'HIGH', color: '#ffffff' },
}
