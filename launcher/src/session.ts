export function parseSession(text:string) {
  const [head,...lines] = text.trim().split(/\r?\n/)
  const fields = head.split(' ')
  if (![19,26].includes(fields.length) || fields.some((v,i)=>i===15 || i===17 ? !/^[\w.-]{1,80}$/.test(v) : !/^\d{1,20}(\.\d+)?$/.test(v))) return
  const [id,frames,time,fps,low,hitches,ram,vram,pressure,loaded,built,skipped,hits,misses,count,,pid,,refusals,missing,damaged,refused,writeFailed,pool,evictions,initialized] = fields.map(Number)
  const marks = lines.map(l=>l.split(',').map(Number))
  if (marks.length!==count || count>128 || marks.some(m=>m.length!==5 || !m.every(Number.isFinite))) return
  return {id,frames,duration:Math.round(time/100)/10,fps,low,hitches,ram,vram,pressure,loaded,built,skipped,hits,misses,marks,rt:fields[15].replaceAll('_',' '),pid,build:fields[17],refusals,missing,damaged,refused,writeFailed,pool,evictions,initialized}
}
