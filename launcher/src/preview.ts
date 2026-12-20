import { invoke } from '@tauri-apps/api/core'
import { state } from './state'
import { esc } from './ui'
import { recommendation } from './quality'
import { parseSession } from './session'

export const reportPanel = `<section class="bench-panel">
  <div class="bench-top"><h2>Benchmark</h2><button class="btn sm" id="bench-read">Refresh</button></div>
  <div id="bench-last"></div><div id="bench-history" aria-live="polite">Reading local runs…</div>
  <div class="bench-keys"><span><kbd>Ctrl + F9</kbd> Record for 60 s or stop</span><span><kbd>Shift + F9</kbd> Mark flicker during a run</span><span><kbd>F10</kbd> Control center</span></div>
</section>`

export async function mountRecommendation() {
  const auto = document.querySelector<HTMLButtonElement>('#zarl-auto')
  if (!auto) return
  try {
    const [ram] = await invoke<[number, unknown, unknown]>('preview_sessions')
    if (!auto.isConnected) return
    const hw = state.hardware
    const plan = recommendation(hw?.vramBytes ?? 0, ram, hw?.logicalCores ?? 0)
    if (auto) {
      auto.dataset.ram = String(ram)
      auto.disabled = !hw?.vramBytes || !ram
      auto.textContent = auto.disabled ? 'Hardware unavailable' : 'Apply recommended · ' + plan.label
    }
    const summary = document.getElementById('plan-summary')
    if (summary && hw?.vramBytes && ram) summary.textContent = [
      hw.gpu, Math.round(hw.vramBytes/2**30)+' GB VRAM', Math.round(ram/1024)+' GB RAM',
      plan.budget + ' MiB video limit', plan.workers+' render workers',
      hw.vendorId === 0x10de ? 'DLSS Quality' : 'FSR Quality'
    ].join('  ·  ')
  } catch { auto.textContent='Hardware unavailable' }
}

export function mountReports() {
  const box = document.getElementById('bench-history')
  const button = document.querySelector<HTMLButtonElement>('#bench-read')
  if (!box || !button) return
  async function refresh() {
    if (!box || !button) return
    button.disabled = true
    try {
      const [ram, raw, session] = await invoke<[number, string[], {started:number,frames:number,micros:number,game_ram:number|null,card:number|null,hitches:number,device_errors:number,discards:boolean}|null]>('preview_sessions')
      if (!box.isConnected) return
      const previous = document.getElementById('bench-last')
      if (previous && session) {
        const fps=session.micros ? (session.frames*1e6/session.micros).toFixed(1)+' FPS sampled' : 'FPS unavailable'
        previous.textContent=['Last Play '+new Date(session.started*1000).toLocaleString(),fps,
          (session.game_ram ?? '—')+' MiB game RAM', (session.card ?? '—')+' MiB VRAM',
          session.hitches+' hitches ≥250 ms',session.device_errors+' GPU error messages',
          ...(session.discards ? ['Texture initialization observed'] : [])].join(' · ')
      }
      const runs = raw.flatMap(s => parseSession(s) ?? [])
      const [r, last] = runs
      if (!r) {
        box.textContent = 'Start a run in gameplay. Repeat the same route and settings to compare results here.'
        return
      }
      const date = (at: number) => esc(new Date(at).toLocaleString())
      const cells = [['Rendered FPS',r.fps],['1% low',r.low || '—'],['Over 50 ms',r.hitches],['VRAM peak',r.vram+' MiB'],['RAM peak',r.ram+' MiB'],['Markers',r.marks.length]]
      box.innerHTML = `<div class="bench-grid">${cells.map(([k,v])=>`<div><small>${k}</small><b>${v}</b></div>`).join('')}</div>
        <p>${date(r.id)} · ${r.rt} · ${r.duration}s · ${r.frames} frames</p>
        ${last ? `<p>Previous run · ${last.fps} FPS (${(r.fps-last.fps).toFixed(1)} FPS change) · ${last.duration}s · ${last.rt}</p>` : ''}
        <details><summary>Cache, memory and markers</summary>
        <p>Session totals · ${r.loaded} pipelines loaded / ${r.built} built / ${r.skipped} skipped · ${r.hits} shader hits / ${r.misses} misses · ${r.refusals} RT allocation refusals</p>
        ${r.missing===undefined?'':`<p>Pipeline cache · ${r.missing} absent · ${r.damaged} damaged · ${r.refused} driver rejections · ${r.writeFailed} write errors</p>
        <p>Streaming pool · ${r.pool} MiB committed · ${r.evictions} warm blocks evicted · ${r.initialized} texture initializations after discard</p>`}
        <p>Max pressure level ${r.pressure} · System RAM and local GPU memory sampled every 500 ms. Build ${r.build}</p>
        ${r.marks.map(([at,ms,ram,vram,p])=>`<p>${(at/1000).toFixed(2)}s · ${ms} ms frame · ${ram} MiB RAM · ${vram} MiB VRAM · pressure ${p}</p>`).join('')}
        <button class="btn sm" id="bench-copy">Copy report</button></details>
        <details><summary>Run history (${runs.length})</summary>${runs.map(x=>`<p>${date(x.id)} · ${x.rt} · ${x.fps} FPS · ${x.low||'—'} low · ${x.build}</p>`).join('')}</details>`
      const copy = box.querySelector<HTMLButtonElement>('#bench-copy')!
      copy.onclick = async () => {
        try { await navigator.clipboard.writeText(JSON.stringify(r,null,2)); copy.textContent='Copied' }
        catch { copy.textContent='Copy unavailable' }
      }
    } catch { box.textContent = 'Could not read benchmark history. Try Refresh.' }
    finally { button.disabled = false }
  }
  button.onclick = () => void refresh()
  void refresh()
}
