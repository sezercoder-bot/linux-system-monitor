import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {summarize} from './pressure.mjs'

const data = readFileSync('samples-demo.jsonl', 'utf8').trim().split('\n')
const result = await summarize(data)
assert.deepEqual([result.cpu.samples, result.cpu.start, result.cpu.longest], [3, 3, 2])
assert.equal(result.ram.start, 2)
assert.equal(result.ram.peakAt, 3)
assert.equal((await summarize([data[1]])).cpu.peak, null)

// All-null CPU readings should leave summary stats empty while still summarizing RAM.
const allNull = await summarize([
  JSON.stringify({cpu_percent: null, used_kib: 100, total_kib: 1000}),
  JSON.stringify({cpu_percent: null, used_kib: 900, total_kib: 1000}),
])
assert.deepEqual(allNull.cpu, {
  samples: 0, mean: null, peak: null, peakAt: null, high: 0, longest: 0, start: null,
})
assert.deepEqual([allNull.ram.high, allNull.ram.longest, allNull.ram.start], [1, 1, 2])

// Boundary thresholds 0 and 100, plus earlier tie-breaking for equal-length streaks.
const tied = [
  JSON.stringify({cpu_percent: 100, used_kib: 0, total_kib: 100}),
  JSON.stringify({cpu_percent: 100, used_kib: 100, total_kib: 100}),
  JSON.stringify({cpu_percent: 0, used_kib: 0, total_kib: 100}),
  JSON.stringify({cpu_percent: 100, used_kib: 50, total_kib: 100}),
  JSON.stringify({cpu_percent: 100, used_kib: 50, total_kib: 100}),
]
const atZero = await summarize(tied, 0)
assert.deepEqual([atZero.cpu.high, atZero.cpu.longest, atZero.cpu.start], [5, 5, 1])
const atHundred = await summarize(tied, 100)
assert.deepEqual([atHundred.cpu.high, atHundred.cpu.longest, atHundred.cpu.start], [4, 2, 1])

for (const rows of [
  [],
  ['null'],
  ['{'],
  [data[0].replace('800', '1001')],
  [JSON.stringify({cpu_percent: -0.1, used_kib: 10, total_kib: 100})],
  [JSON.stringify({cpu_percent: 100.1, used_kib: 10, total_kib: 100})],
  [JSON.stringify({cpu_percent: '50', used_kib: 10, total_kib: 100})],
  [JSON.stringify({cpu_percent: 10, used_kib: -1, total_kib: 100})],
  [JSON.stringify({cpu_percent: 10, used_kib: 10, total_kib: 0})],
  [JSON.stringify({cpu_percent: 10, used_kib: 10.5, total_kib: 100})],
]) {
  await assert.rejects(summarize(rows))
}

for (const badThreshold of [-1, 101, Number.NaN, Number.POSITIVE_INFINITY]) {
  await assert.rejects(summarize(data, badThreshold))
}
