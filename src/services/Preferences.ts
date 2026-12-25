/** Which track of the mix the library list looks at; 'own': none, the key is the user's choice */
export type OfferAfter = 'playhead' | 'last' | 'own'

interface Values {
  /** The mix that was open */
  mix: string
  follow: boolean
  timelineHeight: number
  exactKey: boolean
  offerAfter: OfferAfter
}
const KEYS: Record<keyof Values, string> = {
  mix: 'mix',
  follow: 'follow',
  timelineHeight: 'th',
  exactKey: 'exactKey',
  offerAfter: 'offerAfter',
}

/** What the window remembers. Where storage is forbidden it just forgets */
export class Preferences {
  get mix(): string | null {
    return this.#read('mix')
  }
  set mix(id: string) {
    this.#write('mix', id)
  }
  get follow(): boolean {
    return this.#read('follow') !== '0'
  }
  set follow(on: boolean) {
    this.#write('follow', on ? '1' : '0')
  }
  get offerAfter(): OfferAfter {
    const place = this.#read('offerAfter')
    return place === 'last' || place === 'own' ? place : 'playhead'
  }
  set offerAfter(place: OfferAfter) {
    this.#write('offerAfter', place)
  }
  get exactKey(): boolean {
    return this.#read('exactKey') === '1'
  }
  set exactKey(on: boolean) {
    this.#write('exactKey', on ? '1' : '0')
  }
  get timelineHeight(): number {
    return Number(this.#read('timelineHeight')) || 250
  }
  set timelineHeight(px: number) {
    this.#write('timelineHeight', String(px))
  }

  /** How a mix was last looked at, as text */
  view(id: string): string | null {
    return this.#get(`view:${id}`)
  }
  keepView(id: string, view: string): void {
    this.#set(`view:${id}`, view)
  }

  #read(name: keyof Values): string | null {
    return this.#get(KEYS[name])
  }
  #write(name: keyof Values, value: string): void {
    this.#set(KEYS[name], value)
  }
  #get(key: string): string | null {
    try {
      return localStorage.getItem(key)
    } catch {
      return null
    }
  }
  #set(key: string, value: string): void {
    try {
      localStorage.setItem(key, value)
    } catch {
      /* private mode */
    }
  }
}
