import assert from 'node:assert/strict'
import test from 'node:test'
import { ModelChangeQueue, orderModelChanges } from '../src/lib/modelDebounce.ts'

test('orderModelChanges places renames after non-renames while preserving relative order', () => {
  const input = ['rename-1', 'format-1', 'entityRename-2', 'description-1', 'propertyRename-3', 'summarize-1']
  const ordered = orderModelChanges(input, (k) => k.startsWith('rename-') || k.startsWith('entityRename') || k.startsWith('propertyRename'))
  assert.deepEqual(ordered, ['format-1', 'description-1', 'summarize-1', 'rename-1', 'entityRename-2', 'propertyRename-3'])
})

test('ModelChangeQueue.flush executes non-rename tasks before rename tasks', () => {
  const queue = new ModelChangeQueue(1000)
  const executed: string[] = []
  queue.schedule('rename-42', () => {
    executed.push('rename-42')
  })
  queue.schedule('format-42', () => {
    executed.push('format-42')
  })
  queue.schedule('custom-rename', () => {
    executed.push('custom-rename')
  }, true)
  queue.schedule('desc-42', () => {
    executed.push('desc-42')
  })

  queue.flush()
  assert.deepEqual(executed, ['format-42', 'desc-42', 'rename-42', 'custom-rename'])
  assert.equal(queue.hasPending(), false)
})
