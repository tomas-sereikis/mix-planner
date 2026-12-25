/** Seconds by which a line may miss and still count as met */
export const EPS = 0.02

export const clamp = (value: number, min: number, max: number): number => Math.max(min, Math.min(max, value))

/** The value closest to `target`; the first one when two are equally close */
export const nearest = (values: readonly number[], target: number): number =>
  values.reduce((best, v) => (Math.abs(v - target) < Math.abs(best - target) ? v : best), values[0])
