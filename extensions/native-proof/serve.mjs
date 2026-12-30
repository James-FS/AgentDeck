import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'
export const root = fileURLToPath(new URL('../../',import.meta.url))
export async function fixtureServer(vite) {
  const fixture = async name=>readFile(new URL(name,import.meta.url),'utf8')
  const routes = new Map([
    ['/exn-proof.html',['text/html',await fixture('shell.html')]],
    ['/exn-proof.js',['text/javascript',(await fixture('shell.js')).replace("'./exn-fixture.json'","'./exn-fixture.js'")]],
    ['/exn-fixture.js',['text/javascript','export default '+JSON.stringify(JSON.parse(await fixture('sample.adext')))]],
  ])
  const config = JSON.parse(await readFile(resolve(root,'src-tauri/tauri.conf.json'),'utf8'))
  const url = new URL(config.build.devUrl)
  if (url.hostname !== 'localhost' || config.identifier !== 'dev.agentdeck.p0') throw Error('Only the isolated local debug app is supported')
  const server = await vite({
    root:resolve(root,'src'),cacheDir:resolve(root,'work/exn-vite-cache'),configFile:resolve(root,'src/vite.config.ts'),configLoader:'runner',
    build:{rollupOptions:{input:[resolve(root,'src/index.html'),resolve(root,'src/overlay.html')]}},
    plugins:[{name:'exn-offline-fixture',configureServer(s){s.middlewares.use((req,res,next)=>{
      const route=routes.get(req.url)
      if(!route || req.method!=='GET') return next()
      res.setHeader('Content-Type',route[0]+'; charset=UTF-8');res.setHeader('Cache-Control','no-store');res.end(route[1])
    })}}],server:{host:url.hostname,port:Number(url.port),strictPort:true,hmr:false}
  })
  await server.listen()
  return {server,url}
}
