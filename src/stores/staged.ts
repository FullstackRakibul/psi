// Staged writes and "Written outside review" files per session. Rust holds both
// lists; this store mirrors them for the review card and calls approve, discard,
// revert and keep.
import { defineStore } from 'pinia'
import { reactive } from 'vue'
import { backend } from '../lib/api'
import type { DiffLine, OutsideFile, StagedFile } from '../lib/types'

export const useStaged = defineStore('staged', () => {
  const files = reactive<Record<string, StagedFile[]>>({})
  const outside = reactive<Record<string, OutsideFile[]>>({})
  const busy = reactive<Record<string, boolean>>({})
  const api = () => backend

  /** A `fileStaged` event: replace or add the file's row. */
  function onStaged(sid: string, f: StagedFile) {
    const list = (files[sid] ??= [])
    const i = list.findIndex(x => x.path === f.path)
    if (i >= 0) list[i] = f
    else list.push(f)
  }
  async function refresh(sid: string) {
    const b = await api()
    files[sid] = await b.stagedList(sid)
    outside[sid] = await b.outsideList(sid)
  }
  async function diff(sid: string, path: string): Promise<DiffLine[]> {
    return (await api()).stagedDiff(sid, path)
  }
  async function run<T>(sid: string, f: () => Promise<T>): Promise<T> {
    busy[sid] = true
    try { return await f() } finally { await refresh(sid); busy[sid] = false }
  }
  /** Save every staged file through the guard. A refused file stays staged and the error is thrown. */
  const approve = async (sid: string) => run(sid, async () => (await api()).stagedApprove(sid, null))
  const discard = async (sid: string) => run(sid, async () => (await api()).stagedDiscard(sid, null))
  const revert = async (sid: string, path: string) => run(sid, async () => (await api()).outsideRevert(sid, path))
  const keep = async (sid: string) => run(sid, async () => (await api()).outsideKeep(sid, null))

  /**
   * Before an action that throws the session's staged files away (new session,
   * stopping the agent): ask, and discard them on yes. True when it may go on.
   */
  async function okToDrop(sid: string | null, action: string): Promise<boolean> {
    const n = sid ? files[sid]?.length ?? 0 : 0
    if (!sid || !n) return true
    const what = n === 1 ? '1 staged file will be thrown away.' : `${n} staged files will be thrown away.`
    if (!(await (await api()).confirm(`${what} They were never saved to disk.`, `${action}?`, action))) return false
    await discard(sid)
    return true
  }
  return { files, outside, busy, onStaged, refresh, diff, approve, discard, revert, keep, okToDrop }
})
