import { computed, ref } from 'vue'
import { commands, type ExtensionAction, type ExtensionInfo } from '../../generated/bindings'
import { useDesktop } from '../../app/desktop'
import { usePreferences } from '../../app/preferences'

const translations = {
  zh: {
    label:'本地扩展', enable:'启用并显示', disable:'停用', hide:'隐藏', hidden:'已隐藏', visible:'显示中', off:'未启用',
    overlay:'桌面浮窗', activity:'只读今日 Token 和任务活动摘要', review:'前往扩展中心查看权限并启用',
    failed:'扩展启动失败，请检查扩展包。', shortcut:'隐藏后按 Ctrl+K 搜索扩展名称即可重新显示。',
  },
  en: {
    label:'Local extensions', enable:'Enable and show', disable:'Disable', hide:'Hide', hidden:'Hidden', visible:'Visible', off:'Disabled',
    overlay:'Desktop overlay', activity:"Read today's token count and task activity summary", review:'Review permissions in Extension Center',
    failed:'The extension failed to start. Check the extension package.', shortcut:'After hiding, press Ctrl+K and search for the extension to show it again.',
  },
}

export function useExtensions() {
  const ui = usePreferences()
  const desktop = useDesktop()
  const labels = computed(() => translations[ui.locale])
  const pending = ref(false)
  const failure = ref('')
  const entries = computed(() => {
    if (!desktop.state || desktop.stateError) return []
    return desktop.state.extensions.map(entry => ({
      ...entry,
      displayName: ui.locale === 'en' ? entry.name_en : entry.name,
      displayTitle: ui.locale === 'en' ? entry.title_en : entry.title,
      descriptionText: ui.locale === 'en' ? entry.description_en : entry.description,
    }))
  })

  async function run(entry: ExtensionInfo, action: ExtensionAction) {
    if(pending.value)return false
    pending.value = true
    failure.value = ''
    try {
      const steps: ExtensionAction[] = action === 'Enable' ? ['Enable','Show'] : [action]
      for (const step of steps) {
        const result = await commands.manageExtension(entry.id, step)
        if (result.status === 'error') {
          failure.value = ui.t.desktop.errors[result.error]
          return false
        }
      }
      return true
    } catch (error) {
      console.error(error)
      failure.value = ui.t.desktop.errors.Event
      return false
    } finally {
      await desktop.readState()
      pending.value = false
    }
  }
  return { labels, entries, pending, failure, run }
}
