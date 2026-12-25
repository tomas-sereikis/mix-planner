/** Something being dragged on the timeline */
export interface ClipDrag {
  readonly cursor: 'grabbing' | 'ew-resize'
  /** Whether the mix may go on playing meanwhile */
  readonly keepsPlaying: boolean
  /** `by`: mix seconds since the press; `coarse`: snap to the 32s */
  move(by: number, coarse: boolean): void
  finish(): void
}
