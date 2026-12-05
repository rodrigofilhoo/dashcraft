import { execute } from './ops'
import type { OpsId, OpsOutput, OpsParams } from './ops.gen'

export async function runOp<K extends OpsId>(id: K, params: OpsParams<K>): Promise<OpsOutput<K>> {
  const res = await execute(id, params)
  if (!res.ok) {
    throw new Error(res.error)
  }
  return res.value
}
