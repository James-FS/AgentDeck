// Node 24. The preview and the installed package use the same UI and state machine.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { stripTypeScriptTypes } from 'node:module'

const source = path => readFileSync(join(import.meta.dirname, path), 'utf8').replaceAll('\r\n', '\n')
const js = path => stripTypeScriptTypes(source(path)).trim()
const manifest = JSON.parse(source('manifest.json'))
const sprite = readFileSync(join(import.meta.dirname, 'ui/poses.png')).toString('base64')
const state = Buffer.from(js('src/state.ts')).toString('base64')
const script = js('ui/buddy.ts').replace('../src/state.ts', 'data:text/javascript;base64,' + state)
const page = source('ui/index.html').replace('url(poses.png)', 'url(data:image/png;base64,' + sprite + ')')
const html = page.replace('<script type="module" src="./buddy.ts"></script>',
  '<script type="module">\n' + script + '\nmount(await window.agentdeck)\n</script>')
const icon = readFileSync(join(import.meta.dirname, 'ui/icon.png')).toString('base64')
const pack = {manifest, icon, files: {'main.js': js('src/main.ts'), 'ui/index.html': html}}
const dst = join(import.meta.dirname, 'dist')
mkdirSync(dst, {recursive:true})
const built = JSON.stringify(pack)
writeFileSync(join(dst, manifest.id + '.adext'), built)
const preview = source('preview/index.html')
  .replace('/* PLAYER */', script)
  .replace('/* PLAYER_STYLE */', page.split('<style>')[1].split('</style>')[0])
writeFileSync(join(dst, 'preview.html'), preview)
if (process.argv.includes('--bundle')) {
  writeFileSync(join(import.meta.dirname, '../../src-tauri/src/extensions/builtin.adext'), built)
}
console.log(dst)
