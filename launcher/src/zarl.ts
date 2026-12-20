import { invoke } from '@tauri-apps/api/core'
import { state } from './state'
import { esc } from './ui'
import { saveConfig } from './persistence'
import { setNotice } from './feedback'
import { type Page } from './views'
import { type Config } from './types'
import { applyPreset } from './graphics-presets'
import { reportPanel, mountReports } from './preview'
import { qualityProfile, recommendation } from './quality'


interface CacheSize { name: string; bytes: number; files: number; staleTemporaryBytes: number }

export function safeStartConfig(current: Config): Config {
  const config = structuredClone(current)
  config.launch.customEnv = 'LARP_FRAME_GENERATION=off\nLARP_RR=off\nLARP_NO_TEARING=1\nLARP_VSYNC=1\nLARP_COMPACT_STAGING=1\nLARP_TEX_BLOCK_MB=16'
  config.launch.disableNativeMods = true
  config.launch.useMfgUnlocker = false
  config.launch.allowTearing = false
  config.launch.vsync = true
  config.launch.autoMinimize = false
  return config
}

export async function refreshRecoveryBanner(): Promise<void> {
  const unclean = await invoke<boolean>('zarl_unclean')
  const existing = document.getElementById('zarl-recovery')
  if (!unclean) {
    existing?.remove()
    return
  }
  if (existing) return
  const banner = document.createElement('aside')
  banner.id = 'zarl-recovery'
  banner.className = 'zarl-recovery'
  banner.setAttribute('role', 'status')
  banner.innerHTML = '<strong>Last Play session did not exit cleanly.</strong><span>Safe Start disables frame generation and native mods for one launch.</span><button class="btn primary" type="button" data-action="zarl-safe">Safe Start</button>'
  document.getElementById('app-frame')?.append(banner)
}

export const utilitiesPage: Page = {
  render: () => `
    <div class="zarl-tools">
      <section class="zarl-card"><h2>Graphics profiles</h2><p id="plan-summary">Detecting graphics and memory…</p>
        <div class="zarl-actions"><button class="btn primary" id="zarl-auto" disabled>Apply recommended</button></div>
        <label class="direct-choice"><input type="checkbox" id="city-direct" ${/^LARP_HEAP_DIRECT=(auto|1|on|true)$/im.test(state.config.launch.customEnv ?? "") ? "checked" : ""}> Use direct ReBAR uploads with the next profile <small>Experimental</small></label>
        <div class="zarl-actions"><button class="btn" id="zarl-preset">Full RT</button><button class="btn" id="zarl-fg">Full RT + FSR 2×</button><button class="btn" id="zarl-lite">Lite RTGI</button><button class="btn" id="zarl-lite-fg">Lite + FSR 2×</button>
        <button class="btn" id="zarl-undo" disabled>Undo preset</button></div>
        <p class="zarl-muted">All profiles keep the world at 100%. Lite RTGI uses a 256 MiB position pool and skips extra vertex copies for moving geometry. Use Full RT if you see lighting changes. FSR 2× adds generated frames.</p>
        <div class="zarl-spec"><span>Adaptive streaming</span><span>16 MiB texture blocks</span><span>6 recording workers</span></div>
      </section>
      ${reportPanel}
      <section class="zarl-card"><h2>Game files and drivers</h2><div class="zarl-actions"><button class="btn" data-tab="Saves">Save backup & restore</button><button class="btn" data-tab="System">Get runtimes</button><button class="btn" id="zarl-drs">Verify NVIDIA profile</button></div>
        <p id="zarl-drs-result" aria-live="polite"></p>

      </section>
      <section class="zarl-card"><div class="zarl-card-head"><h2>Smart Cache Inspector</h2><button class="btn" id="zarl-scan">Inspect caches</button></div>
        <p>Exact file sizes from your configured cache folder. Shader translations and pipeline blobs are protected.</p>
        <div id="zarl-cache-results" aria-live="polite">Select Inspect caches to scan.</div>
        <button class="btn" id="zarl-clean" disabled>Remove temporary writes older than 7 days</button>
      </section>
      <section class="zarl-card"><h2>Custom environment variables</h2>
        <p>One uppercase LARP_* or ZARL_* name per line, in KEY=VALUE form. Overrides apply to Play and Prepare Shaders. Use # for comments.</p>
        <label for="zarl-env">Engine overrides</label><textarea id="zarl-env" rows="7" spellcheck="false" placeholder="LARP_TEX_BLOCK_MB=16\nLARP_COMPACT_STAGING=1">${esc(state.config.launch.customEnv ?? '')}</textarea>
        <div class="zarl-actions"><button class="btn primary" id="zarl-env-save">Save overrides</button><button class="btn" type="button" data-action="zarl-safe">Safe Start once</button></div>
      </section>
    </div>`,
  mounted: () => {
    mountReports()
    const output = document.getElementById('zarl-cache-results')!
    const scan = async (cleanup = false) => {
      output.textContent = cleanup ? 'Cleaning abandoned temporary writes…' : 'Inspecting…'
      const sizes = await invoke<CacheSize[]>('zarl_cache', { cleanup })
      if (!output.isConnected) return
      if (cleanup) return scan(false)
      output.innerHTML = sizes.map(s => `<div class="zarl-cache-row"><strong>${esc(s.name)}</strong><span>${s.bytes.toLocaleString()} bytes</span><span>${s.files.toLocaleString()} files</span></div>`).join('')
      cleanButton.disabled = !sizes.some(s => s.staleTemporaryBytes > 0)
    }
    const action = (id: string, run: () => Promise<unknown>) => {
      const button = document.getElementById(id) as HTMLButtonElement
      button.onclick = async () => { button.disabled = true; try { await run() } catch (e) { setNotice(e, true) } finally { if (button.isConnected) button.disabled = false } }
    }
    const scanButton = document.querySelector<HTMLButtonElement>('#zarl-scan')!
    const cleanButton = document.querySelector<HTMLButtonElement>('#zarl-clean')!
    const inspect = async (cleanup: boolean) => {
      scanButton.disabled = true
      cleanButton.disabled = true
      try {
        await scan(cleanup)
      } catch (error) {
        setNotice(error, true)
      } finally {
        scanButton.disabled = false
      }
    }
    scanButton.onclick = () => { void inspect(false) }
    cleanButton.onclick = () => { void inspect(true) }
    action('zarl-env-save', async () => {
      const previous = state.config.launch.customEnv
      state.config.launch.customEnv = (document.getElementById('zarl-env') as HTMLTextAreaElement).value
      try { await saveConfig('Environment overrides saved') } catch (e) { state.config.launch.customEnv = previous; throw e }
    })
    action('zarl-drs', async () => {
      const result = await invoke<string>('zarl_drs')
      const target = document.getElementById('zarl-drs-result')
      if (target) target.textContent = result
    })
    const undo = document.getElementById('zarl-undo') as HTMLButtonElement
    const editor = document.getElementById('zarl-env') as HTMLTextAreaElement
    let restore: (() => void) | undefined
    undo.onclick = () => { restore?.(); restore = undefined; undo.disabled = true }
    for (const choice of ['auto','lite','lite-fg','preset','fg']) {
      action('zarl-'+choice, async () => {
        const hw=state.hardware
        const plan=recommendation(hw?.vramBytes ?? 0, Number(document.getElementById('zarl-auto')?.dataset.ram), hw?.logicalCores ?? 0)
        const auto=choice==='auto'
        const lite=auto ? plan.lite : choice.startsWith('lite')
        const generated=choice.endsWith('fg')
        const previousEnv = state.config.launch.customEnv ?? ''
        const profile = qualityProfile(previousEnv, generated, lite, (document.getElementById('city-direct') as HTMLInputElement).checked)
        if (hw && hw.vendorId !== 0x10de) profile.settings.upscaler='fsr'
        if (auto) {
          profile.launch.cardBudget=plan.budget
          profile.launch.subrenderWorkers=plan.workers
          profile.launch.customEnv=profile.launch.customEnv?.replace('LARP_HOST_RAM_FLOOR_MB=1536','LARP_HOST_RAM_FLOOR_MB='+plan.floor)
        }
        const launch = Object.fromEntries(Object.keys(profile.launch).map(key =>
          [key, state.config.launch[key as keyof Config['launch']]]))
        const settings = Object.fromEntries(Object.keys(profile.settings).map(key =>
          [key, state.pendingSettingWrites[key] ?? state.values[key] ?? 'default']))
        const syncEditor = (before: string, after: string) => {
          if (editor.value === before.replace(/\r\n/g, '\n')) editor.value = after
        }
        restore = () => {
          syncEditor(profile.launch.customEnv ?? '', previousEnv)
          ;(document.getElementById('city-direct') as HTMLInputElement).checked = /^LARP_HEAP_DIRECT=(auto|1|on|true)$/im.test(previousEnv)
          applyPreset({ launch, settings }, 'Previous graphics settings')
        }
        syncEditor(previousEnv, profile.launch.customEnv ?? '')
        applyPreset(profile, (lite ? 'Lite RTGI' : 'Full RT') + (generated ? ' + FSR 2×' : ''))
        undo.disabled = false
      })
    }
  },
}

