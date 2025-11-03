import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  // Make production asset URLs relative so tauri://localhost can load them
  base: './',
  server: {
    // Ensure the dev server matches tauri.conf.json build.devPath
    port: 5173,
    strictPort: true,
  },
  build: {
    // optional; Vite defaults to "dist" already
    outDir: 'dist'
  }
})
