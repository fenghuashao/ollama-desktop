import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { invoke } from '@tauri-apps/api/core'
import { AppSettings } from '../types'

interface SettingsState extends AppSettings {
  updateSettings: (settings: Partial<AppSettings>) => void
  resetSettings: () => void
}

const DEFAULT_SETTINGS: AppSettings = {
  ollamaHost: 'http://127.0.0.1:11434',
  theme: 'system',
  fontSize: 'medium',
  autoCheckUpdates: true,
  showTimestamp: true,
  compatibilityCheckInterval: 60,
  proxyMode: 'direct'
}

const syncProxyMode = (mode: string): void => {
  invoke('set_proxy_mode', { mode }).catch(() => {
    /* main-thread proxy preference is optional */
  })
}

export const useSettingsStore = create<SettingsState>()(
  persist(
    (set) => ({
      ...DEFAULT_SETTINGS,
      updateSettings: (newSettings) => {
        set((state) => {
          const updated = { ...state, ...newSettings }
          // If proxy mode changed, notify the Rust side
          if (newSettings.proxyMode && newSettings.proxyMode !== state.proxyMode) {
            syncProxyMode(newSettings.proxyMode)
          }
          return updated
        })
      },
      resetSettings: () => {
        set(DEFAULT_SETTINGS)
        syncProxyMode(DEFAULT_SETTINGS.proxyMode)
      }
    }),
    {
      name: 'app-settings',
      onRehydrateStorage: () => (state) => {
        // Sync proxy settings on app start
        if (state) {
          syncProxyMode(state.proxyMode)
        }
      }
    }
  )
)
