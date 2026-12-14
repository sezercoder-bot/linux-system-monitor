import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {summarize} from './pressure.mjs'
const data = readFileSync('samples-demo.jsonl','utf8').trim().split('\n')
const result = await summarize(data)
assert.deepEqual([result.cpu.samples, result.cpu.start, result.cpu.longest], [3,3,2])
assert.equal(result.ram.start, 2)
assert.equal(result.ram.peakAt, 3)
assert.equal((await summarize([data[1]])).cpu.peak, null)
for (const rows of [[],['null'],['{'],[data[0].replace('800','1001')]])
  await assert.rejects(summarize(rows))
await assert.rejects(summarize(data,101))
