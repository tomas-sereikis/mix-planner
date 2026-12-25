/// <reference types="vite/client" />
import type { App } from '#app/App'

declare global {
  var mixPlanner: App

  /** WebKit's own pinch events */
  interface GestureEvent extends UIEvent {
    readonly scale: number
    readonly clientX: number
  }
  interface WindowEventMap {
    gesturestart: GestureEvent
    gesturechange: GestureEvent
    gestureend: GestureEvent
  }
}
