/** How far the mouse is from where it was pressed */
export interface DragStep {
  /** Mix seconds to the right */
  seconds: number
  /** Pixels */
  down: number
  /** Snap to the 32s */
  coarse: boolean
}

/** Something being dragged on the timeline */
export interface ClipDrag {
  readonly cursor: 'grabbing' | 'ew-resize' | 'ns-resize'
  /** Whether the mix may go on playing meanwhile */
  readonly keepsPlaying: boolean
  move(step: DragStep): void
  finish(): void
}
