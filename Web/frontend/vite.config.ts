import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import federation from '@originjs/vite-plugin-federation'
import { federationCssLifecycle } from './vite-plugins/federationCssLifecycle'

const assetDir = 'mf/transcriptico/base/assets'

export default defineConfig(() => {
  const isHTTPS = process.env.npm_lifecycle_event === 'dev:https'

  return {
    plugins: [
      react(),
      tailwindcss(),
      federationCssLifecycle(),
      federation({
        name: 'transcriptico-mf',
        filename: 'remoteEntry.js',
        exposes: {
          './App': './src/App.tsx',
        },
        shared: {
          react: { version: '19.1.0' },
          'react-dom': { version: '19.1.0' },
          'react-router-dom': { version: '7.5.3' },
        },
      }),
    ],
    worker: {
      format: 'es' as const,
    },
    build: {
      cssCodeSplit: false,
      minify: false,
      sourcemap: false,
      chunkSizeWarningLimit: 1000,
      target: 'es2022',
      outDir: 'dist',
      assetsDir: assetDir,
      emptyOutDir: true,
      rollupOptions: {
        output: {
          chunkFileNames: `${assetDir}/[hash].js`,
          entryFileNames: `${assetDir}/[hash].js`,
          assetFileNames: `${assetDir}/[hash][extname]`,
        },
      },
    },
    server: {
      port: 9851,
      cors: true,
      allowedHosts: ['dev2.99.web.tr', 'dev2-transcriptico.99.web.tr'],
      proxy: {
        '/ms/transcriptico-server': {
          target: 'http://localhost:9853',
          changeOrigin: true,
          ws: true,
        },
        '/ms/transcriptico': {
          target: 'http://localhost:9852',
          changeOrigin: true,
          ws: true,
        },
      },
      watch: {
        usePolling: true,
        interval: 300,
      },
      headers: {
        'Cross-Origin-Opener-Policy': 'same-origin',
        'Cross-Origin-Embedder-Policy': 'credentialless',
      },
      ...(isHTTPS
        ? {
            https: {
              key: './localhost-key.pem',
              cert: './localhost.pem',
            },
          }
        : {}),
    },
    preview: {
      host: true,
      port: 9851,
      strictPort: true,
      cors: true,
      allowedHosts: ['dev2.99.web.tr', 'dev2-transcriptico.99.web.tr'],
      headers: {
        'Cross-Origin-Opener-Policy': 'same-origin',
        'Cross-Origin-Embedder-Policy': 'credentialless',
      },
      proxy: {
        '/ms/transcriptico-server': {
          target: 'http://localhost:9853',
          changeOrigin: true,
          ws: true,
        },
        '/ms/transcriptico': {
          target: 'http://localhost:9852',
          changeOrigin: true,
          ws: true,
        },
      },
    },
  }
})
