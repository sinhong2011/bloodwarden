import { readFileSync, mkdirSync, copyFileSync, writeFileSync, readdirSync, realpathSync } from 'node:fs'
import { resolve, dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { icon } from './icons.mjs'

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, '..')
const project = 'https://github.com/sinhong2011/bloodwarden'
const groups = [
  ['快速入門', 'Get started', [
    ['start', '開始使用', 'First steps'], ['keepass', 'KeePass 檔案', 'KeePass files'],
    ['accounts', '帳戶與分頁', 'Accounts and tabs'],
  ]],
  ['日常操作', 'Everyday use', [
    ['palette', '搜尋與命令面板', 'Search and commands'], ['generator', '密碼產生器', 'Generator'],
    ['browser', '瀏覽器與通行金鑰', 'Browser and passkeys'], ['transfers', '匯入與匯出', 'Import and export'],
  ]],
  ['參考資料', 'Reference', [
    ['shortcuts', '鍵盤快捷鍵', 'Keyboard shortcuts'], ['cli', '命令列工具', 'Command line'],
    ['build', '建置與測試', 'Build and test'],
  ]],
]
const ids = groups.flatMap(g => g[2].map(row => row[0]))
const media = ['vault.png', 'zh-vault.png', 'overlay.png', 'zh-overlay.png']
const html = s => s.replaceAll('&', '&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const json = value => JSON.stringify(value).replaceAll('<', '\\u003c')
const file = id => id === 'start' ? 'index.html' : id + '.html'
const read = name => readFileSync(join(here, name), 'utf8').replaceAll('\r\n','\n')
const lang = code => (zh, en) => code === 'en' ? en : zh
const key = /^(?:Ctrl\+.+|Alt\+.+|Enter|Esc|Tab|↑|↓)$/
function inline(s) {
  const tokens = /`([^`]+)`|\*\*(.+?)\*\*|\[([^\]]+)\]\(([^)]+)\)/g
  let text = '', start = 0
  for (const token of s.matchAll(tokens)) {
    const [match, code, bold, label, url] = token
    text += html(s.slice(start, token.index))
    if (code) text += '<code>' + html(code) + '</code>'
    if (bold) {
      const tag = key.test(bold) ? 'kbd' : 'strong'
      text += `<${tag}>${html(bold)}</${tag}>`
    }
    if (url) {
      const id = url.replace(/\.md$/, '')
      if (!ids.includes(id) && !url.startsWith('https://')) throw Error('Invalid guide link ' + url)
      text += `<a href="${html(ids.includes(id) ? file(id) : url)}">${html(label)}</a>`
    }
    start = token.index + match.length
  }
  return text + html(s.slice(start))
}

// This project uses one paragraph per line and a small, escaped Markdown subset.
// The index and table of contents are built in the same pass as the visible page.
export function parse(id, code, source) {
  const t = lang(code)
  const [h1, intro, ...lines] = source.trim().split('\n')
  if (!h1.startsWith('# ') || !intro?.trim()) throw Error('Missing heading or intro in ' + id)
  const title = h1.slice(2)
  const sections = [], body = []
  let list = '', section, warnings = 0
  function switchList(type) {
    if (list && list !== type) body.push('</'+list+'>')
    if (type && list !== type) body.push('<'+type+'>')
    list = type
  }
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim()
    const item = line.match(/^(-|\d+\.) (.*)$/)
    switchList(!item ? '' : item[1] === '-' ? 'ul' : 'ol')
    if (!line) continue
    if (line.startsWith('## ')) {
      const label = line.slice(3)
      const anchor = label.toLowerCase().replace(/[^\p{L}\p{N}]+/gu,'-').replace(/^-|-$/g,'')
      if (!anchor || sections.some(s => s.anchor === anchor)) throw Error('Duplicate heading in ' + id)
      section = { label, anchor, text: '' }
      sections.push(section)
      body.push(`<h2 id="${anchor}" tabindex="-1">${html(label)}<a class="anchor" aria-label="${t('連到','Link to ')}${html(label)}" href="#${anchor}">#</a></h2>`)
      continue
    }
    if (line.startsWith('```')) {
      const block = []
      while (++i < lines.length && lines[i] !== '```') block.push(lines[i])
      if (i >= lines.length) throw Error('Open code block in ' + id)
      if (section) section.text += ' ' + block.join(' ')
      body.push(`<div class="code-block"><div><span>${html(line.slice(3))}</span><button data-copy="code">${icon('copy')}${t('複製','Copy')}</button></div><pre tabindex="0"><code>${html(block.join('\n'))}</code></pre></div>`)
      continue
    }
    if (section) section.text += ' ' + line.replace(/[*`]/g,'').replace(/\]\([^)]+\)/g,'').replace(/^[\d. >!\[-]+/,'')
    if (item) body.push('<li>' + inline(item[2]) + '</li>')
    else if (line.startsWith('![')) {
      const [, alt, name] = line.match(/^!\[(.+?)\]\(([^)]+)\)$/) || []
      if (!media.includes(name)) throw Error('Unexpected screenshot ' + line)
      body.push(`<figure><button class="zoom-trigger" aria-label="${t('放大圖片','Expand screenshot')}"><img src="${name}" width="1190" height="800" alt="${html(alt)}"><span>${icon('zoom')}</span></button></figure>`)
    } else if (line.startsWith('> ')) {
      const warning = line.startsWith('> ! ')
      if (warning) warnings++
      body.push(`<aside class="note${warning?' warn':''}">${icon(warning?'warning':'info')}<p>${inline(line.slice(warning?4:2))}</p></aside>`)
    } else {
      if (line.startsWith('#')) throw Error('Use ## for sections in ' + id)
      body.push('<p>' + inline(line) + '</p>')
    }
  }
  switchList('')
  return {id, title, source, intro, warnings, sections, body: body.join('\n')}
}

function render(page, code, search) {
  const {id, title, intro, sections, source, body} = page
  const t = lang(code), en = code === 'en'
  const base = en ? '../' : ''
  const other = (en ? '../' : 'en/') + file(id)
  const group = groups.find(g => g[2].some(row=>row[0] === id))
  const nav = groups.map(([zh, eng, rows]) => `<section><h2>${t(zh,eng)}</h2>
    ${rows.map(([slug, a, b]) => `<a href="${file(slug)}"${slug===id?' aria-current="page"':''}>${icon(slug)}${t(a,b)}</a>`).join('')}</section>`).join('')
  const toc = sections.map(s => `<a href="#${s.anchor}">${html(s.label)}</a>`).join('')
  const pos = ids.indexOf(id)
  const pager = [-1,1].map(delta => {
    const to = ids[pos + delta]
    if (!to) return ''
    const [, zh, eng] = groups.flatMap(g=>g[2]).find(row=>row[0] === to)
    return `<a class="${delta<0?'prev':'next'}" href="${file(to)}">${icon('arrow')}<span><small>${delta<0?t('上一篇','Previous'):t('下一篇','Next')}</small>${t(zh,eng)}</span></a>`
  }).join('')
  const contents = t('本頁目錄','On this page'), docs = t('使用指南','Documentation')
  const searchLabel = t('搜尋文件','Search docs')
  const close = `<button aria-label="${t('關閉','Close')}" class="close">${icon('close')}</button>`
  return `<!doctype html>
<html lang="${code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="description" content="${html(intro.replace(/[*`]/g,''))}">
<title>${html(title)} · Bloodwarden ${docs}</title>
<link rel="alternate" hreflang="${en?'zh-TW':'en'}" href="${other}">
<link rel="icon" href="${base}bloodwarden.png">
<script>try{const p=localStorage.getItem('bw-doc-theme');if(p==='dark'||p==='light')document.documentElement.dataset.theme=p}catch{}</script>
<link rel="stylesheet" href="${base}site.css">
<script type="application/json" id="pages">${json(search)}</script>
<script type="application/json" id="markdown">${json(source)}</script>
<script defer src="${base}site.js"></script>
</head>
<body id="top">
<a href="#guide" class="skip">${t('前往本文','Skip to content')}</a>
<header><div class="wrap bar">
  <button id="menu" aria-label="${t('導覽選單','Navigation menu')}" aria-haspopup="dialog">${icon('menu')}</button>
  <a class="brand" href="index.html"><img src="${base}bloodwarden.png" width="29" height="29" alt="">Bloodwarden</a>
  <span class="product">${docs}</span>
  <button id="search" aria-haspopup="dialog" aria-label="${searchLabel}">${icon('search')}<span>${searchLabel}</span><kbd>Ctrl K</kbd></button>
  <a class="locale" lang="${en?'zh-TW':'en'}" href="${other}">${icon('translate')}${t('English','繁體中文')}</a>
  <button id="theme" aria-label="${t('切換顏色主題','Toggle theme')}">${icon('dark')}${icon('light')}</button>
  <a class="repo" href="${project}">GitHub ${icon('external')}</a>
</div></header>
<div class="wrap grid">
  <nav class="rail" id="nav" aria-label="${docs}">${nav}</nav>
  <main id="guide">
    <div class="tools"><span>${t(group[0],group[1])}</span>
      <button data-copy="page" title="${t('複製 Markdown 原文','Copy as Markdown')}">${icon('copy')}${t('複製本頁','Copy page')}</button>
    </div>
    <article><h1>${html(title)}</h1><p class="intro">${inline(intro)}</p>
      <details class="mobile-toc"><summary>${contents}${icon('down')}</summary><nav>${toc}</nav></details>
      ${body}
    </article>
    <nav class="pager" aria-label="${t('相鄰文章','Adjacent pages')}">${pager}</nav>
    <footer>Bloodwarden · ${docs}<a href="#top">${t('回到頂端','Back to top')}${icon('up')}</a></footer>
  </main>
  <aside class="side"><h2>${contents}</h2><nav aria-label="${contents}">${toc}</nav>
    <div class="links">
      <a href="${id}.md" download>${icon('file')}${t('下載 Markdown','Save Markdown')}</a>
      <a href="${project}/issues">${icon('external')}${t('回報問題','Report an issue')}</a>
    </div>
  </aside>
</div>
<dialog id="drawer" aria-label="${docs}"><div>${docs}${close}</div></dialog>
<dialog id="finder" aria-label="${searchLabel}">
  <div class="field">${icon('search')}<input aria-label="${searchLabel}" role="combobox" aria-expanded="true" aria-autocomplete="list" aria-controls="results" autocomplete="off" spellcheck="false" placeholder="${t('搜尋指南或輸入快捷鍵…','Search guides or shortcuts…')}"><button class="close">Esc</button></div>
  <div id="results" role="listbox" aria-label="${t('搜尋結果','Search results')}"></div>
  <div class="help"><span><kbd>↑</kbd><kbd>↓</kbd> ${t('選擇','Select')}</span><span><kbd>Enter</kbd> ${t('開啟','Open')}</span></div>
</dialog>
<dialog id="viewer" aria-label="${t('介面預覽','Screenshot')}">${close}<img alt=""></dialog>
<div role="status" id="status"></div>
</body></html>`
}

export function build(dir = join(root,'dist/docsite')) {
  mkdirSync(dir, {recursive:true})
  for (const file of ['site.css','site.js']) copyFileSync(join(here,file),join(dir,file))
  copyFileSync(join(root,'assets/bloodwarden.png'),join(dir,'bloodwarden.png'))
  writeFileSync(join(dir,'.nojekyll'),'')
  writeFileSync(join(dir,'README.md'), '# Bloodwarden\n\n[開啟使用指南](index.html) · [Open the guides](en/index.html)\n')
  const all = {}
  for (const code of ['zh-TW','en']) {
    const folder = join(dir,code === 'en' ? 'en' : '')
    mkdirSync(folder,{recursive:true})
    const entries = readdirSync(join(here,'content',code)).filter(f=>f.endsWith('.md'))
    if (entries.length !== ids.length) throw Error('Check the guide list for ' + code)
    const pages = ids.map(id => {
      // Keep screenshots reachable both from the repository and from the offline Markdown.
      const source = read('content/'+code+'/'+id+'.md').replaceAll('](../../../docs/screenshots/', '](')
      return parse(id,code,source)
    })
    all[code] = pages
    const search = pages.map(({id, title, intro, sections}) => ({title, href:file(id), intro, sections}))
    for (const page of pages) {
      writeFileSync(join(folder,file(page.id)),render(page,code,search))
      writeFileSync(join(folder,page.id+'.md'),page.source)
    }
    for (const name of media.filter(x=>x.startsWith('zh-') === (code==='zh-TW'))) {
      copyFileSync(join(root,'docs/screenshots',name),join(folder,name))
    }
    writeFileSync(join(folder,'search.json'),JSON.stringify(search))
    writeFileSync(join(folder,'llms.txt'),'# Bloodwarden\n\n'+pages.map(p=>'- ['+p.title+']('+p.id+'.md)').join('\n')+'\n')
  }
  return all
}
if (import.meta.main ?? (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href)) {
  const dir = process.argv[2] ? resolve(process.argv[2]) : join(root,'dist/docsite')
  build(dir)
  console.log('Built ' + ids.length * 2 + ' guides in ' + dir)
}
