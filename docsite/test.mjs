import assert from 'node:assert/strict'
import { test, after } from 'node:test'
import { existsSync, readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { build, parse } from './build.mjs'

const output = mkdtempSync(join(tmpdir(), 'bloodwarden-guides-'))
after(() => rmSync(output,{recursive:true,force:true}))
const guides = build(output)
const text = name => readFileSync(name,'utf8')
const filename = page => (page.id === 'start' ? 'index' : page.id) + '.html'

test('each translation covers the same tasks, warnings and illustrations', () => {
  const shape = list => list.map(({id, body, sections, warnings}) => ({
    id, warnings, sections:sections.length, images:body.match(/<figure>/g)?.length,
    steps:body.match(/<li>/g)?.length, examples:body.match(/<pre /g)?.length,
  }))
  assert.deepEqual(shape(guides.en),shape(guides['zh-TW']))
  assert.ok(guides.en.length >= 10)
})

for (const [locale,pages] of Object.entries(guides)) {
  const dir = locale === 'en' ? join(output,'en') : output
  const search = JSON.parse(text(join(dir,'search.json')))
  test(locale + ' offline pages, navigation, linked media and anchors resolve', () => {
    for (const page of pages) {
      const doc = text(join(dir,filename(page)))
      assert.ok(doc.includes('<html lang="'+locale+'">'))
      assert.equal(doc.match(/aria-current="page"/g)?.length,1)
      assert.equal(doc.match(/<h1>/g)?.length,1)
      assert.equal(doc.match(/<nav class="rail"[^>]*>(.*?)<\/nav>/s)[1].match(/<a /g).length,pages.length)
      assert.ok(page.sections.length >= 2)
      for (const [,url] of doc.matchAll(/(?:href|src)="([^"]+)"/g)) {
        if (/^https:\/\//.test(url)) continue
        const [relative,hash] = url.split('#')
        const arrival = resolve(dir,relative || filename(page))
        assert.ok(existsSync(arrival), page.id + ' → ' + url)
        if (hash) assert.ok(text(arrival).includes('id="'+hash+'"'),url)
      }
      assert.equal(text(join(dir,page.id+'.md')),page.source)
      for (const [,target] of page.source.matchAll(/\]\(([^)]+)\)/g)) {
        if (!target.startsWith('https://')) assert.ok(existsSync(join(dir,target)),target)
      }
      assert.ok(!doc.includes('undefined') && !doc.includes('localhost:'))
    }
  })
  test(locale + ' offline and hosted indexes have identical headings and destinations', () => {
    assert.equal(search.length,pages.length)
    for (const [i,page] of pages.entries()) {
      const doc = text(join(dir,filename(page)))
      const embedded = doc.match(/id="pages">(.+?)<\/script>/)[1]
      assert.deepEqual(JSON.parse(embedded),search)
      assert.equal(search[i].href,filename(page))
      for (const section of search[i].sections) {
        assert.ok(doc.includes('id="'+section.anchor+'"'))
        assert.ok(section.text.trim().length)
      }
    }
    assert.ok(JSON.stringify(search).includes('has:otp'))
    const commands = search.find(page => page.href === 'cli.html')
    assert.ok(commands.sections.some(section => section.text.includes('cw list Example')))
  })
}

test('markup stays inert and invalid guide links fail at build time', () => {
  const prefix = '# Demo\nIntro\n## Section\n'
  const parseBody = s => parse('demo','en',prefix+s).body
  assert.ok(!parseBody('<script>alert(1)</script>').includes('<script>'))
  assert.throws(()=>parseBody('[click](javascript:bad)'))
  assert.throws(()=>parseBody('[missing](missing.md)'))
  assert.throws(()=>parseBody('```powershell\nunclosed'))
  assert.throws(()=>parseBody('## Section'))
})
