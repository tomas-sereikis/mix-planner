import './styles/timeline.css'
import './styles/library.css'
import './styles/base.css'
import { App } from '#app/App'

const app = new App()
// For the end-to-end tests and the console
globalThis.mixPlanner = app
void app.start()
