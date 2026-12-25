export interface SpeedPoint {
  /** Seconds */
  x: number
  speed: number
}
const FLAT = 1e-12

const slope = (a: SpeedPoint, b: SpeedPoint): number => (b.x > a.x ? (b.speed - a.speed) / (b.x - a.x) : 0)
/** Time from point `a` to `x`, before point `b` */
const part = (a: SpeedPoint, b: SpeedPoint, x: number): number => {
  const k = slope(a, b)
  return Math.abs(k) < FLAT ? (x - a.x) / a.speed : Math.log1p((k * (x - a.x)) / a.speed) / k
}

/**
 * How fast something is played, second by second: straight lines between the points, the same speed on beyond them.
 * Two points at one place make a jump. The Rust side has the same in `speed.rs`; both must agree on where a beat falls.
 */
export class SpeedCurve {
  readonly points: readonly SpeedPoint[]
  readonly #sinceFirst: number

  constructor(points: readonly SpeedPoint[]) {
    const same = points.every((p) => Math.abs(p.speed - points[0].speed) < 1e-9)
    this.points = same ? [{ x: 0, speed: points[0].speed }] : points
    this.#sinceFirst = this.#timeSinceFirst(0)
  }

  get isConstant(): boolean {
    return this.points.length === 1
  }
  speedAt(x: number): number {
    const next = this.points.findIndex((p) => p.x > x)
    if (next < 0) return this.points[this.points.length - 1].speed
    if (!next) return this.points[0].speed
    const [a, b] = [this.points[next - 1], this.points[next]]
    return a.speed + slope(a, b) * (x - a.x)
  }
  /** Time it takes to play up to `x` */
  timeOf(x: number): number {
    return this.#timeSinceFirst(x) - this.#sinceFirst
  }
  /** What is heard after that time */
  placeAt(time: number): number {
    const { points } = this
    let left = time + this.#sinceFirst
    if (left <= 0) return points[0].x + left * points[0].speed
    for (let i = 1; i < points.length; i++) {
      const [a, b] = [points[i - 1], points[i]],
        whole = part(a, b, b.x)
      if (left < whole) {
        const k = slope(a, b)
        return a.x + (Math.abs(k) < FLAT ? left * a.speed : (a.speed * Math.expm1(k * left)) / k)
      }
      left -= whole
    }
    const last = points[points.length - 1]
    return last.x + left * last.speed
  }
  /** As the backend reads it: one speed, or second:speed pairs. The same text is the same sound */
  toString(): string {
    if (this.isConstant) return String(this.points[0].speed)
    return this.points.map((p) => `${Number(p.x.toFixed(6))}:${Number(p.speed.toFixed(9))}`).join(',')
  }

  #timeSinceFirst(x: number): number {
    const { points } = this
    if (x <= points[0].x) return (x - points[0].x) / points[0].speed
    let time = 0
    for (let i = 1; i < points.length; i++) {
      if (x < points[i].x) return time + part(points[i - 1], points[i], x)
      time += part(points[i - 1], points[i], points[i].x)
    }
    const last = points[points.length - 1]
    return time + (x - last.x) / last.speed
  }
}
