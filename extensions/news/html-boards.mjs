// Private, bounded HTML reader for two known public layouts. It never creates a DOM,
// executes markup, loads resources, follows links, or falls back to another board.
const VOID = new Set('area base br col embed hr img input link meta param source track wbr'.split(' '))
const ENT = {amp:'&',lt:'<',gt:'>',quot:'"',apos:"'",nbsp:' '}
const unescape = s=>s.replace(/&(#x[\da-f]+|#\d+|amp|lt|gt|quot|apos|nbsp);/gi,(whole,n)=>{
  if(n[0]!=='#')return ENT[n.toLowerCase()]??whole
  const code=n[1].toLowerCase()==='x'?parseInt(n.slice(2),16):Number(n.slice(1))
  return Number.isInteger(code)&&code>0&&code<=0x10ffff&&!(code>=0xd800&&code<=0xdfff)?String.fromCodePoint(code):''
})
const plain=s=>unescape(s).replace(/\s+/g,' ').trim()
function attr(s,name) {
  const re=/(?:^|\s)([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>\x60]+))/g
  for(const m of s.matchAll(re))if(m[1].toLowerCase()===name)return unescape(m[2]??m[3]??m[4]??'')
  return ''
}
const has=(node,cls)=>node.classes.includes(cls)
function article(href) {
  let url
  try{url=new URL(href,'https://m.ithome.com')}catch{return}
  if(url.protocol!=='https:'||url.username||url.password||url.port||url.search||url.hash)return
  if(url.hostname==='m.ithome.com'){
    const m=/^\/html\/(\d{1,12})\.htm$/.exec(url.pathname);if(m)return [m[1],url.href]
  }
  if(url.hostname==='www.ithome.com'){
    const m=/^\/0\/(\d{1,6})\/(\d{1,6})\.htm$/.exec(url.pathname);if(m)return [m[1]+m[2],url.href]
  }
}
export function parseHtmlBoard(source,input) {
  if(source!=='ithome'&&source!=='github-trending')throw Error('source')
  if(typeof input!=='string'||new TextEncoder().encode(input).length>2097152)throw Error('size')
  const github=source==='github-trending',stack=[],out=[],seen=new Set()
  const html=input.replace(/<!--[\s\S]*?-->|<(script|style)\b[^>]*>[\s\S]*?<\/\1\s*>/gi,'')
  const tokens=/<![^>]*>|<\/?([A-Za-z][\w:-]*)((?:"[^"]*"|'[^']*'|[^"'<>])*)>|([^<]+)/g
  let count=0,days=0
  const last=(condition)=>stack.findLast(condition)
  function finish(n){
    const label=plain(n.text)
    if(n.kind==='day-label'&&n.group){n.group.day=label==='日榜';if(n.group.day)days++}
    if(n.kind==='title'&&n.item)n.item.title=label.slice(0,300)
    if(n.kind==='summary'&&n.item&&!n.item.summary)n.item.summary=label.slice(0,700)
    if(n.kind==='daily-stars'&&n.item){
      const m=/^([\d,]+) stars? today$/i.exec(label);if(m){const v=Number(m[1].replaceAll(',',''));if(Number.isSafeInteger(v))n.item.starsToday=v}
    }
    if(n.kind==='result'&&n.item?.id&&n.item.title&&!seen.has(n.item.id)){
      if(out.length>=1000)throw Error('shape');seen.add(n.item.id);out.push({...n.item,rank:out.length+1})
    }
  }
  for(const m of html.matchAll(tokens)){
    if(++count>200000)throw Error('shape')
    if(m[3]!==undefined){for(const n of stack)if(n.capture&&n.text.length<2200)n.text+=m[3].slice(0,2200-n.text.length);continue}
    if(!m[1])continue
    const tag=m[1].toLowerCase()
    if(m[0][1]==='/'){
      const i=stack.findLastIndex(n=>n.tag===tag)
      if(i>=0)while(stack.length>i)finish(stack.pop())
      continue
    }
    if(VOID.has(tag)||m[2].endsWith('/'))continue
    if(stack.length>96)throw Error('shape')
    const n={tag,classes:attr(m[2],'class').split(/\s+/),text:''},owner=last(x=>x.kind==='result'),group=last(x=>x.kind==='rank-group')
    if(github){
      if(tag==='article'&&has(n,'Box-row')){n.kind='result';n.item={source}}
      if(owner&&tag==='a'&&last(x=>x.tag==='h2')){
        const slug=attr(m[2],'href').match(/^\/([A-Za-z0-9-]+\/[A-Za-z0-9._-]+)$/)?.[1]
        if(slug){owner.item.id=slug;owner.item.title=slug;owner.item.url='https://github.com/'+slug}
      }
      if(owner&&tag==='p'){n.kind='summary';n.capture=true;n.item=owner.item}
      if(owner&&tag==='span'&&has(n,'float-sm-right')){n.kind='daily-stars';n.capture=true;n.item=owner.item}
    }else{
      if(tag==='div'&&has(n,'rank'))n.kind='rank-group'
      if(group&&tag==='div'&&has(n,'rank-name')){n.group=group;n.kind='day-label';n.capture=true}
      if(group?.day&&tag==='a'&&last(x=>has(x,'rank-box'))){
        const got=article(attr(m[2],'href'))
        if(got){n.kind='result';n.item={source,id:got[0],url:got[1]}}
      }
      if(owner&&tag==='p'&&has(n,'plc-title')){n.kind='title';n.capture=true;n.item=owner.item}
    }
    stack.push(n)
  }
  // Known source shape is required. If one drifts, preserve its previous snapshot.
  if(!out.length||(!github&&days!==1))throw Error('shape')
  return out
}
