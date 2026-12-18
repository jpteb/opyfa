import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// https://vite.dev/config/
export default defineConfig({
  // Supports both root hosting (Cloudflare Pages / custom domain) and subpath hosting (GitHub Pages /opyfa/)
  base: process.env.VITE_BASE_PATH || './',
  plugins: [react()],
  server: {
    allowedHosts: true,
    fs: {
      strict: false,
    },
  },
});
