import { shallowRef } from 'vue'
import { commands, type Action, type NewsStatus } from '../../generated/bindings'
import { panelCatalog, type PanelRecord } from './panelCatalog'

function record({ digest, enabled }: NewsStatus): PanelRecord {
  return {
    id: 'agentdeck.news', digest, granted: enabled ? digest : null, version: '1.3.0',
    title: { zh: '资讯中心', en: 'News' },
    description: { zh: '浏览微博、百度、V2EX、IT之家和 GitHub 热榜。知乎热榜和哔哩哔哩全站排行榜需手动读取。', en: 'Read Weibo, Baidu, V2EX, IT Home and GitHub Trending. Load Zhihu and Bilibili rankings manually.' },
    domains: ['api.weibo.cn', 'top.baidu.com', 'www.v2ex.com', 'm.ithome.com', 'github.com', 'api.zhihu.com', 'api.bilibili.com'],
    retained: { zh: '榜单快照、已读标记、稍后读和排序偏好。网络使用系统代理设置。打开外部网页前会再次确认。', en: 'Snapshots, read markers, saved stories and preferences. Uses system proxy settings. External links require confirmation.' },
  }
}

export async function newsHost() {
  const records = shallowRef<PanelRecord[] | null>(null)
  async function control(action: Action, digest: string) {
    const result = await commands.newsPanel(action, digest)
    if (result.status === 'error') throw Error(result.error)
    if (action === 'Status' || action === 'Grant' || action === 'Revoke')
      records.value = result.data ? [record(result.data)] : []
  }
  await control('Status', '')
  let closing = Promise.resolve()
  return panelCatalog({
    records,
    grant: key => control('Grant', key.digest),
    revoke: key => control('Revoke', key.digest),
    async open({digest}, anchor) {
      await closing
      const bounds = () => {
        const {left,top,right,bottom} = anchor.getBoundingClientRect()
        const px = (v:number) => Math.round(v * devicePixelRatio)
        return {x:px(left),y:px(top),width:px(right)-px(left),height:px(bottom)-px(top)}
      }
      await control({Open:bounds()}, digest)
      const resize = new ResizeObserver(() => {
        if (anchor.isConnected && anchor.clientWidth) void control({Resize:bounds()}, digest)
      })
      resize.observe(anchor)
      return () => {
        resize.disconnect()
        closing = control('Close', digest)
      }
    },
  },localStorage)
}
