// The public subset used by this plugin. No dependency on the workbench or its IPC types.
export type ActivitySummary = {
  asOfMs: number
  localDay: string
  collection: 'ready' | 'paused' | 'unavailable'
  task: 'active' | 'unconfirmed' | 'quiet'
  lastCompletedAtMs: number | null
  today: {state:'known', tokens:number} | {state:'empty' | 'unavailable'}
}

export type Pose = 'idle' | 'work' | 'sleep' | 'celebrate' | 'wave'
interface Context {
  views: { open(id: string, initial: null): Promise<void> }
  activity: { summary(): Promise<ActivitySummary> }
}
export interface Extension {
  commands: Record<string, (ctx:Context) => Promise<void>>
  onRequest(ctx:Context, viewId:string, message:unknown): Promise<ActivitySummary>
}
export interface View {
  locale: 'zh' | 'en'
  request(message:'summary'): Promise<ActivitySummary>
  on(event:'activity.summaryChanged', listener:()=>void): void
  on(event:'placement', listener:(below:boolean)=>void): void
}
