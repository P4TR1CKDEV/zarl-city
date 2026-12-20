import type { LaunchOptions } from './types'

export function qualityProfile(previous: string, generated: boolean, lite = false, direct = false) {
  const overrides = [
    'LARP_TEX_BLOCK_MB=16', 'LARP_COMPACT_STAGING=1', 'LARP_HOST_RAM_FLOOR_MB=1536',
    'LARP_NO_TEARING=1', 'LARP_VSYNC=1', 'LARP_CARD_HEAP_MB=32', direct ? 'LARP_HEAP_DIRECT=auto' : 'LARP_HEAP_DIRECT=0', 'LARP_AUDIO_ASYNC=1',
    'LARP_LAZY_DRAWN_REPLAY=1', 'LARP_COALESCE_SENDS=1', 'LARP_SESSION_WATCH=1',
  ]
  const managed = new Set([...overrides.map(line => line.split('=')[0]),
    'LARP_RT', 'LARP_RT_POSITIONS_MB', 'LARP_LAZY_PIPELINES', 'LARP_TEARING', 'LARP_FRAME_GENERATION', 'LARP_FRAME_GENERATOR', 'LARP_SUBRENDER_WORKERS',
    'LARP_RR', 'LARP_KEPT_MIPS_MB', 'LARP_CARD_BUDGET', 'LARP_STREAM_BUDGET', 'LARP_MIP_BIAS', 'LARP_TEXTURE_DROP'])
  const extra = previous.split(/\r?\n/).filter(line => !managed.has(line.split('=')[0].trim()))
  const launch: Partial<LaunchOptions> = {
    console: 'series-s', resolution: '1920x1080', vsync: true, allowTearing: false,
    streamBudget: null, cardBudget: null, keptMipsMb: null, mipBias: null, lazyPipelines: true, rt: lite ? 'lite' : 'hardware', subrenderWorkers: 6, useMfgUnlocker: false,
    customEnv: [...extra, ...overrides].join('\n').trim(),
  }
  return { launch, settings: {
    ray_reconstruction: 'off', neural_rendering: 'off', frame_warp: 'off', upscaler: 'dlss', upscaler_mode: 'quality', frame_generator: 'fsr',
    frame_generation: generated ? '2x' : 'default',
    draw_scale: '100%', crowd_density: '100%', traffic_density: '100%', texture_detail: 'full',
  } }
}



export function recommendation(bytes:number, ramMiB:number, threads:number) {
  const mb = Math.floor(bytes/1048576)
  const lite = mb<=9216 || ramMiB<20480
  const budget = Math.max(1,Math.floor(mb*(lite ? 0.875 : 0.91)))
  const workers = Math.max(5,Math.min(lite ? 6 : 8,Math.floor(threads/2)))
  const floor = ramMiB>=24000 ? 3072 : ramMiB>=12000 ? 2048 : 1024
  return {lite,budget,workers,floor,label:lite ? 'Lite RTGI' : 'Full RT'}
}
