// Rebuild the review candidate without npm, native execution or network access.
import {readFile,writeFile} from 'node:fs/promises'
import {channels} from './session.mjs'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'
const source=name=>readFile(new URL(name,import.meta.url),'utf8')
const strip=code=>code.replace(/^import [^\n]+\n/gm,'').replace(/^export (?!default)/gm,'')
export async function packageText(){
  const model=strip(await source('model.mjs')),session=strip(await source('session.mjs')),reader=strip(await source('reader.mjs'))
  const adapters=strip(await source('html-boards.mjs'))
  const main=adapters+'\n'+model+'\n'+session+`
let session
export default {
  commands:{async open(ctx){
    // No transport, storage or opener in this review candidate. Re-consent is
    // required when native capabilities and the package digest change.
    session=await newsSession();session.active(true,true)
    await ctx.views.open('board',{locale:'zh',theme:'system',material:'plain'})
  }},
  async onRequest(_ctx,view,cmd){
    if(view!=='board'||!session)throw Error('inactive')
    if(cmd.type==='visibility'){session.active(true,cmd.shown===true);return session.snapshot()}
    return session.request(cmd)
  }
}`
  const script='const channels='+JSON.stringify(channels)+';\n'+reader+`
const api=await window.agentdeck
await mountNews(document.querySelector('#reader'),{request:cmd=>api.request(cmd),visibility:shown=>api.request({type:'visibility',shown})},api.initial||{})
`
  const html='<div id="reader"></div><style>'+await source('reader.css')+'</style><script type="module">'+script.replaceAll('</script','<\\/script')+'</script>'
  return JSON.stringify({manifest:{id:'agentdeck.news',name:'资讯',nameEn:'News',version:'0.1.0-offline',apiVersion:'1.1',
    description:'本机阅读 · 离线验证版本',descriptionEn:'Local reading · offline review candidate',main:'main.js',
    contributes:{commands:{open:{title:'打开资讯',titleEn:'Open news'}},views:{board:{surface:'panel',entry:'board.html'}}},permissions:{}},
    files:{'main.js':main,'board.html':html}})+'\n'
}
if(process.argv[1] && pathToFileURL(resolve(process.argv[1])).href===import.meta.url){
  const output=new URL('news.adext',import.meta.url),text=await packageText()
  if(process.argv.includes('--check')){if(await readFile(output,'utf8')!==text)throw Error('Stale news.adext')}
  else await writeFile(output,text)
}
