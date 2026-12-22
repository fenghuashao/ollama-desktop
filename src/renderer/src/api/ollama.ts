import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import semver from 'semver'
import {
  OllamaModel,
  SystemStatus,
  VersionCompatibility,
  CompatibilityLevel,
  VersionInfo
} from '../types'

const COMPATIBILITY_CONFIG: VersionCompatibility = {
  minVersion: '0.1.0',
  supportedFeatures: {
    streaming: { minVersion: '0.1.5' },
    json_mode: { minVersion: '0.1.20' },
    function_calling: { minVersion: '0.2.0' },
    create_model: { minVersion: '0.0.0' },
    pull_model: { minVersion: '0.0.0' },
    delete_model: { minVersion: '0.0.0' }
  }
}

type ChatMessage = { role: string; content: string }

type ChunkPayload = { streamId: string; content: string }

/**
 * Thin renderer-side facade over the Rust core.
 * Every call goes through a Tauri command, so all HTTP/resource handling stays in Rust.
 */
export class OllamaAPI {
  async updateHost(host: string): Promise<void> {
    await invoke('update_host', { host })
  }

  async getVersion(): Promise<VersionInfo> {
    const version = await invoke<string>('get_version')
    return { version }
  }

  async checkSystemStatus(): Promise<SystemStatus> {
    try {
      return await invoke<SystemStatus>('check_system_status')
    } catch {
      return {
        isRunning: false,
        version: 'unknown',
        memoryUsage: 0,
        cpuUsage: 0,
        lastChecked: Date.now(),
        compatibility: 'incompatible',
        supportedFeatures: []
      }
    }
  }

  checkCompatibility(version: string): CompatibilityLevel {
    if (!semver.valid(version)) {
      return 'outdated'
    }
    if (semver.lt(version, COMPATIBILITY_CONFIG.minVersion)) {
      return 'incompatible'
    }
    if (semver.lt(version, '0.1.20')) {
      return 'outdated'
    }
    return 'compatible'
  }

  getSupportedFeatures(version: string): string[] {
    if (!semver.valid(version)) return []
    return Object.keys(COMPATIBILITY_CONFIG.supportedFeatures).filter((feature) => {
      const config = COMPATIBILITY_CONFIG.supportedFeatures[feature]
      return semver.gte(version, config.minVersion)
    })
  }

  async getModels(): Promise<OllamaModel[]> {
    return invoke<OllamaModel[]>('get_models')
  }

  async pullModel(name: string, _stream = false): Promise<void> {
    await invoke('pull_model', { name })
  }

  async deleteModel(name: string): Promise<void> {
    await invoke('delete_model', { name })
  }

  async showModel(name: string): Promise<unknown> {
    return invoke('show_model', { name })
  }

  async copyModel(source: string, destination: string): Promise<void> {
    await invoke('copy_model', { source, destination })
  }

  async listRunningModels(): Promise<{ models: { name: string; model: string }[] }> {
    try {
      const models = await invoke<{ name: string; model: string }[]>('list_running_models')
      return { models }
    } catch {
      return { models: [] }
    }
  }

  async stopModel(model: string): Promise<void> {
    await invoke('stop_model', { name: model })
  }

  async startModel(model: string): Promise<void> {
    await invoke('start_model', { name: model })
  }

  async chat(model: string, messages: ChatMessage[]): Promise<{ message: { role: string; content: string } }> {
    const content = await invoke<string>('chat_once', { model, messages })
    return { message: { role: 'assistant', content } }
  }

  async streamChat(
    model: string,
    messages: ChatMessage[],
    onChunk: (content: string) => void
  ): Promise<void> {
    const streamId =
      typeof crypto !== 'undefined' && 'randomUUID' in crypto
        ? crypto.randomUUID()
        : `${Date.now()}-${Math.random()}`

    const unlisten = await listen<ChunkPayload>('chat://chunk', (event) => {
      if (event.payload.streamId === streamId) {
        onChunk(event.payload.content)
      }
    })

    try {
      await invoke('chat_stream', { model, messages, streamId })
    } finally {
      unlisten()
    }
  }
}

export const ollamaAPI = new OllamaAPI()
