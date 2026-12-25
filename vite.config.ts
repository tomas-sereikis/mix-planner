import { defineConfig } from 'vite'

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  // The oldest macOS the app runs on has Safari 15
  build: { target: 'safari15' },
})
