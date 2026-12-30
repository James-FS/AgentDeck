import { onScopeDispose } from 'vue'

export function useRefreshQueue<Query>(read: (query: Query, isCurrent: () => boolean) => Promise<void>) {
  let active: object | undefined
  let pending: { query: Query } | undefined

  function cancel() {
    active = undefined
    pending = undefined
  }

  function finish(request: object) {
    if (active !== request) return
    active = undefined
    if (pending) void start(pending.query)
  }

  // A manual or scope-changing request takes precedence over queued work.
  async function start(query: Query) {
    pending = undefined
    const request = {}
    active = request
    try {
      await read(query, () => active === request)
    } finally {
      finish(request)
    }
  }

  function refresh(query: Query) {
    if (active) pending = { query }
    else return start(query)
  }

  onScopeDispose(cancel)
  return { start, refresh, cancel }
}
