import { onBeforeUnmount, ref } from 'vue'
import { defineStore } from 'pinia'
import { commands, type DesktopError, type DesktopState_Serialize, type ScanProgress_Serialize, type UsageUpdated_Serialize } from '../generated/bindings'

export function protectDraft(guard: () => boolean) {
  const { guards } = useDesktop()
  guards.add(guard)
  onBeforeUnmount(() => guards.delete(guard))
}

export const useDesktop = defineStore('desktop', () => {
  const state = ref<DesktopState_Serialize>()
  const stateError = ref(false)
  const languageError = ref<DesktopError | 'Event'>()
  const resources = ref(0)
  const projectJump = ref(0)
  const usage = ref(0)
  const usageChange = ref<UsageUpdated_Serialize>()
  const quota = ref(0)
  const summary = ref(0)
  const progress = ref<ScanProgress_Serialize>()
  const guards = new Set<() => boolean>()
  let stateRequest = 0

  async function readState() {
    const request = ++stateRequest
    try {
      const next = await commands.getDesktopState()
      if (request !== stateRequest) return
      state.value = next
      stateError.value = false
    } catch (error) {
      console.error(error)
      if (request === stateRequest) stateError.value = true
    }
  }

  function confirmClose(message: string) {
    return ![...guards].some(guard => guard()) || window.confirm(message)
  }

  return { state, stateError, languageError, resources, projectJump, usage, usageChange, quota, summary, progress, guards, readState, confirmClose }
})
