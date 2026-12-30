// A second plugin in the isolated test profile. It uses the same window API,
// no summary grant, and no code or sprite from Chestnut.
export const clock = {
  manifest: {
    id:'sample.clock', name:'样例时钟', nameEn:'Sample Clock', version:'0.1.0', apiVersion:'1.0', main:'plugin.js',
    description:'只显示时间',descriptionEn:'Local time only',permissions:{},
    contributes:{
      commands:{start:{title:'显示时钟',titleEn:'Show clock'}},
      views:{clock:{entry:'clock.html',surface:'overlay',width:160,height:80,hit:{x:0,y:0,width:160,height:80}}}
    }
  },
  files:{
    'plugin.js': `export default {
      commands:{async start(ctx){await ctx.views.open('clock',null)}},
      async onRequest(ctx){return ctx.activity.summary()}
    }`,
    'clock.html': `<!doctype html><output></output><script type="module">
      const api = await window.agentdeck
      const output = document.querySelector('output')
      const tick = () => { output.textContent = new Date().toLocaleTimeString() }
      tick()
      setInterval(tick, 1000)
      try { await api.request('summary'); output.dataset.permission='granted' }
      catch(error) { output.dataset.permission = String(error) }
    </script>`
  }
}
