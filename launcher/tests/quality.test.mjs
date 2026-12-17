import assert from 'node:assert/strict'
import test from 'node:test'
import { qualityProfile } from '../src/quality.ts'

test('Quality keeps full world settings and leaves frame generation optional', () => {
  for (const fg of [false, true]) {
    const { settings, launch } = qualityProfile('', fg)
    assert.equal(settings.frame_generation, fg ? '2x' : 'default')
    for (const key of ['draw_scale', 'traffic_density', 'crowd_density']) assert.equal(settings[key], '100%')
    assert.equal(settings.texture_detail, 'full')
    assert.equal(launch.streamBudget, null)
    assert.equal(launch.allowTearing, false)
    assert.equal(launch.resolution, '1920x1080')
  }
})
test('Profile removes conflicting overrides and preserves unrelated lines on reapply', () => {
  const { launch } = qualityProfile('LARP_RT=off\r\n# custom\nZARL_TEST=1\nLARP_TEX_BLOCK_MB=64\nLARP_FRAME_GENERATION=2x', false)
  assert.match(launch.customEnv, /# custom\nZARL_TEST=1/)
  assert.doesNotMatch(launch.customEnv, /off|64|GENERATION/)
  assert.equal(qualityProfile(launch.customEnv, false).launch.customEnv, launch.customEnv)
})
test('Lite RTGI survives conflicting custom overrides and preserves the world', () => {
  const { launch, settings } = qualityProfile('LARP_RT=off\nLARP_RT_POSITIONS_MB=1024', true, true)
  assert.equal(launch.rt, 'lite')
  assert.doesNotMatch(launch.customEnv, /LARP_RT=/)
  assert.match(launch.customEnv, /LARP_HEAP_DIRECT=0/)
  assert.match(qualityProfile('', false, true, true).launch.customEnv, /LARP_HEAP_DIRECT=auto/)
  assert.equal(settings.frame_generation, '2x')
  assert.equal(settings.texture_detail, 'full')
  assert.equal(qualityProfile('', false).launch.rt, 'hardware')
})
