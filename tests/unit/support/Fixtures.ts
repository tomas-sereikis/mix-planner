import assert from 'node:assert/strict'
import { Mix } from '#domain/Mix'
import type { PlayableTrack } from '#domain/Track'

export class Fixtures {
  /** Twelve and a half 32s long, the first one half a second in */
  static track(bpm: number, over: Partial<PlayableTrack> = {}): PlayableTrack {
    const phrase = (32 * 60) / bpm
    return {
      file: `${bpm}-0.5`,
      title: 'T',
      artist: 'A',
      bpm,
      key: '8m',
      grid: 0.5,
      len: 0.5 + 12.5 * phrase,
      phrases: Array.from({ length: 13 }, (_, i) => 0.5 + i * phrase),
      stars: 0,
      plays: 0,
      year: 2024,
      added: 0,
      folder: 'Techno',
      hidden: false,
      ...over,
    }
  }
  static mix(...tempos: number[]): Mix {
    const mix = new Mix()
    for (const bpm of tempos) mix.add(Fixtures.track(bpm))
    return mix
  }
  static close(actual: number, expected: number, tolerance = 1e-6): void {
    assert.ok(Math.abs(actual - expected) < tolerance, `${actual} ≠ ${expected}`)
  }
  static withinUnit(gains: readonly number[], note = ''): void {
    for (const gain of gains) assert.ok(gain >= -1e-9 && gain <= 1 + 1e-9, `${note} ${gain}`)
  }
}
