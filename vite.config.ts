import path from 'node:path'
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Tauri expects a fixed dev port and writes the production bundle to ../dist
export default defineConfig({
  plugins: [react()],
  root: path.resolve(__dirname, 'src/renderer'),
  resolve: {
    alias: { '@': path.resolve(__dirname, 'src/renderer/src') }
  },
  build: {
    outDir: path.resolve(__dirname, 'dist'),
    emptyOutDir: true,
    target: 'es2022'
  },
  server: {
    port: 1420,
    strictPort: true,
    clearScreen: false
  }
})
