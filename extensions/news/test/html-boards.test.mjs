import test from 'node:test'
import assert from 'node:assert/strict'
import {createBoards} from '../model.mjs'
import {parseHtmlBoard} from '../html-boards.mjs'
const block=(name,href,label)=>'<div class="rank"><div class="rank-name">'+name+'</div><div class="rank-box"><a href="'+href+'"><p class="plc-title">'+label+'</p><p>do not treat footer as headline</p></a></div></div>'
test('IT Home only accepts the named day group and its specific article title',()=>{
  const body=block('周榜','/html/11.htm','weekly')+block('日榜','/html/12.htm','A &amp; B')+block('热评','/html/13.htm','comments')
  assert.deepEqual(parseHtmlBoard('ithome',body),[{source:'ithome',id:'12',url:'https://m.ithome.com/html/12.htm',title:'A & B',rank:1}])
  assert.throws(()=>parseHtmlBoard('ithome',body+block('日榜','/html/14.htm','second day')))
  assert.throws(()=>parseHtmlBoard('ithome',block('日榜','https://outside.invalid/html/11.htm','other domain')))
})
test('GitHub requires a repo heading; optional daily stars stay distinct from total',()=>{
  const repo='<article class="Box-row"><h2><a href="/sample/repo">sample / repo</a></h2><p>Safe &lt;text&gt;.</p><a href="/sample/repo/stargazers">100,000</a><span class="float-sm-right"> 7 stars today </span></article>'
  assert.deepEqual(parseHtmlBoard('github-trending',repo+repo),[{source:'github-trending',id:'sample/repo',title:'sample/repo',url:'https://github.com/sample/repo',summary:'Safe <text>.',starsToday:7,rank:1}])
  assert.equal(parseHtmlBoard('github-trending',repo.replace('7 stars today','missing'))[0].starsToday,undefined)
  assert.throws(()=>parseHtmlBoard('github-trending','<script>'+repo+'</script>'))
  assert.throws(()=>parseHtmlBoard('ithome',repo));assert.throws(()=>parseHtmlBoard('github-trending','a'.repeat(2*1024*1024+1)))
})

test('persists a daily star increment without inventing a value on another source',async()=>{
  const data={source:'github-trending',id:'sample/repo',url:'https://github.com/sample/repo',title:'sample/repo',rank:1,starsToday:7}
  const cache=createBoards({readSource:async()=>[data],clock:()=>100});cache.setActive(true,true);await cache.refresh('github-trending')
  const restored=createBoards({readSource:async()=>[],previous:cache.snapshot()})
  assert.equal(restored.snapshot().boards['github-trending'].items[0].starsToday,7)
})
