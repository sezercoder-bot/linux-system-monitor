import { createInterface } from 'node:readline'
import { pathToFileURL } from 'node:url'

// One pass and constant space, even for an open pipe.
export async function summarize(lines, threshold = 85) {
  if (!Number.isFinite(threshold) || threshold < 0 || threshold > 100)
    throw Error('Expected threshold from 0 to 100')
  const metric = () => ({ samples: 0, mean: null, peak: null, peakAt: null,
    high: 0, longest: 0, start: null })
  const cpu = metric(), ram = metric()
  let rows = 0
  function observe(m, value, run) {
    if (value === null) return 0
    m.samples++
    m.mean += (value - m.mean) / m.samples
    if (m.peak === null || value > m.peak) {
      m.peak = value
      m.peakAt = rows
    }
    if (value < threshold) return 0
    m.high++
    if (++run > m.longest) {
      m.longest = run
      m.start = rows - run + 1
    }
    return run
  }
  let cpuRun = 0, ramRun = 0
  for await (const line of lines) {
    rows++
    let r
    try { r = JSON.parse(line) } catch { throw Error('Invalid JSON at row ' + rows) }
    if (!Number.isSafeInteger(r?.total_kib) || r.total_kib <= 0 ||
        !Number.isSafeInteger(r.used_kib) || r.used_kib < 0 || r.used_kib > r.total_kib ||
        !(r.cpu_percent === null || (Number.isFinite(r.cpu_percent) &&
          r.cpu_percent >= 0 && r.cpu_percent <= 100))) throw Error('Invalid sample at row ' + rows)
    cpuRun = observe(cpu, r.cpu_percent, cpuRun)
    ramRun = observe(ram, 100 * (r.used_kib / r.total_kib), ramRun)
  }
  if (!rows) throw Error('Empty stream')
  return {rows, threshold, cpu, ram}
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const input = createInterface({input: process.stdin, crlfDelay: Infinity})
  try {
    console.log(JSON.stringify(await summarize(input, Number(process.argv[2] ?? 85)), null, 2))
  } catch (err) {
    console.error(err.message)
    process.exitCode = 1
  } finally { input.close() }
}
