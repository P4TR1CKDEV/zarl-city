import test from 'node:test'
import assert from 'node:assert/strict'
import { parseSession } from '../src/session.ts'
import { recommendation } from '../src/quality.ts'

test('8 GiB preview keeps headroom and scales workers',()=>{
  assert.deepEqual(recommendation(8*2**30,16384,16),{budget:7168,workers:6,floor:2048,lite:true,label:'Lite RTGI'})
  assert.equal(recommendation(12*2**30,32768,8).workers,5)
  assert.equal(recommendation(12*2**30,32768,8).lite,false)
})
test('Run metrics, markers and corrupt reports',()=>{
  const run='123 3000 60000 50.00 28.01 5 12000 6800 1 123 4 45 6000 3 1 LITE_RTGI 123 build-xyz 0\n134,33.2,12000,6800,1'
  assert.equal(parseSession(run).marks[0][1],33.2)
  assert.equal(parseSession(run).duration,60)
  const full=parseSession(run.replace('build-xyz 0','build-xyz 0 41 2 3 4 1250 66 77'))
  assert.equal(full.refused,3)
  assert.equal(full.initialized,77)
  assert.equal(parseSession(run.split('\n')[0]),undefined)
  assert.equal(parseSession(run.replace('build-xyz','<x>')),undefined)
})
