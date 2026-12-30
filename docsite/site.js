'use strict'
const $ = selector => document.querySelector(selector)
const t = (zh, en) => document.documentElement.lang === 'en' ? en : zh
const getJSON = id => JSON.parse($(id).textContent)
const data = getJSON('#pages')
const drawer = $('#drawer')
const finder = $('#finder')
const results = $('#results')
const input = $('#finder input')
const viewer = $('#viewer')
const toc = [...document.querySelectorAll('.side nav a')]
const headings = [...document.querySelectorAll('article h2')]
const mobile = matchMedia('(max-width:800px)')
const nav = $('#nav')

// Keep one navigation tree and one keyboard focus order at any width.
function moveNav() {
  if (mobile.matches) drawer.append(nav)
  else {
    if (drawer.open) drawer.close()
    $('.grid').prepend(nav)
  }
}
mobile.addEventListener('change',moveNav)
moveNav()
$('#menu').onclick = () => drawer.showModal()
for (const dialog of document.querySelectorAll('dialog')) {
  dialog.querySelector('.close').onclick = () => dialog.close()
  dialog.addEventListener('click', e => {
    if (e.target !== dialog) return
    const r = dialog.getBoundingClientRect()
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialog.close()
  })
}
$('#theme').onclick = () => {
  const root = document.documentElement
  const current = root.dataset.theme || (matchMedia('(prefers-color-scheme:dark)').matches ? 'dark' : 'light')
  root.dataset.theme = current === 'dark' ? 'light' : 'dark'
  try { localStorage.setItem('bw-doc-theme',root.dataset.theme) } catch {}
}
document.querySelectorAll('.zoom-trigger').forEach(button => {
  button.onclick = () => {
    const original = button.querySelector('img')
    const large = viewer.querySelector('img')
    large.src = original.src
    large.alt = original.alt
    viewer.showModal()
    viewer.scrollLeft = 0
    viewer.scrollTop = 0
  }
})

let queued = false
function updateContents() {
  queued = false
  let i = headings.findLastIndex(node => node.getBoundingClientRect().top <= 120)
  if (window.innerHeight + scrollY >= document.documentElement.scrollHeight - 3) i = headings.length - 1
  toc.forEach((link, j) => {
    if (j === Math.max(i, 0)) link.setAttribute('aria-current','location')
    else link.removeAttribute('aria-current')
  })
}
function queueContents() {
  if (!queued) requestAnimationFrame(updateContents)
  queued = true
}
addEventListener('scroll',queueContents,{passive:true})
addEventListener('resize',queueContents)
addEventListener('pageshow',queueContents)
updateContents()
$('.mobile-toc nav').addEventListener('click', () => { $('.mobile-toc').open = false })

let timer
function announce(message) {
  const status = $('#status')
  clearTimeout(timer)
  status.textContent = message
  timer = setTimeout(() => {status.textContent = ''},2200)
}
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    const prev = document.activeElement
    const temp = document.createElement('textarea')
    temp.value = text
    temp.style.cssText = 'position:fixed;left:-9999px;top:0'
    document.body.append(temp)
    temp.select()
    try { return document.execCommand('copy') }
    catch { return false }
    finally {
      temp.remove()
      prev?.focus({preventScroll:true})
    }
  }
}
document.querySelectorAll('[data-copy]').forEach(button => {
  button.onclick = async () => {
    const page = button.dataset.copy === 'page'
    const ok = await copy(page ? getJSON('#markdown') : button.closest('.code-block').querySelector('code').textContent)
    announce(ok ? (page ? t('已複製 Markdown','Markdown copied') : t('已複製指令','Copied'))
      : t('無法存取剪貼簿，請手動複製','Clipboard unavailable. Copy the text manually.'))
  }
})

const norm = s => s.normalize('NFKC').toLowerCase()
let selected = 0
function highlight(target, text, words) {
  const term = words.find(word => text.toLowerCase().includes(word))
  if (!term) {
    target.textContent = text
    return
  }
  const pos = text.toLowerCase().indexOf(term)
  const mark = document.createElement('mark')
  mark.textContent = text.slice(pos,pos+term.length)
  const start = target.localName === 'small' ? Math.max(0,pos-18) : 0
  target.append((start ? '…' : '') + text.slice(start,pos),mark,text.slice(pos+term.length))
}
function select(i, scroll = true) {
  const options = results.querySelectorAll('a')
  if (!options.length) return
  selected = (i + options.length) % options.length
  options.forEach((option,j) => option.setAttribute('aria-selected',String(j === selected)))
  input.setAttribute('aria-activedescendant',options[selected].id)
  if (scroll) options[selected].scrollIntoView({block:'nearest'})
}
function query() {
  const words = norm(input.value.trim()).split(/\s+/).filter(Boolean)
  const matches = []
  for (const page of data) {
    const rows = [{label:'',text:page.intro.replace(/[*`]/g,'')},...page.sections]
    let best
    for (const row of rows) {
      const fields = [norm(page.title),norm(row.label),norm(row.text),norm(page.href.split('.')[0])]
      const scores = words.map(word => fields.findIndex(field => field.includes(word)))
      if (scores.includes(-1)) continue
      const score = scores.reduce((n,index) => n + [12,8,row.anchor ? 3 : 5,2][index],0)
      if (!best || score > best.score) best = {row,score}
    }
    if (best) matches.push({page,...best})
  }
  matches.sort((a,b)=>b.score-a.score)
  results.replaceChildren()
  input.removeAttribute('aria-activedescendant')
  if (!matches.length) {
    const p = document.createElement('p')
    p.textContent = t('找不到相符的指南。試試「保險庫」或「Ctrl+K」。','No guides found. Try “vault” or “Ctrl+K”.')
    results.append(p)
    return
  }
  for (const [i, {page,row}] of matches.entries()) {
    const link = document.createElement('a')
    link.href = page.href + (row.anchor ? '#' + row.anchor : '')
    link.setAttribute('role','option')
    link.id = 'result-' + i
    link.tabIndex = -1
    highlight(link, page.title, words)
    const sub = document.createElement('small')
    const detail = words.some(w => norm(row.text).includes(w)) ? row.text : row.label || row.text
    highlight(sub, detail.trim(), words)
    link.append(sub)
    link.addEventListener('pointermove', () => { if (selected!==i) select(i,false) })
    link.addEventListener('click', () => finder.close())
    results.append(link)
  }
  results.scrollTop = 0
  select(0,false)
}
function toggleSearch() {
  if (finder.open) { finder.close(); return }
  drawer.close()
  viewer.close()
  input.value = ''
  query()
  finder.showModal()
  input.focus()
}
$('#search').onclick = toggleSearch
input.oninput = query
input.addEventListener('keydown',event=>{
  if (event.isComposing || event.keyCode===229) return
  if (['ArrowDown','ArrowUp','Enter'].includes(event.key)) event.preventDefault()
  if (event.key==='ArrowDown') select(selected+1)
  if (event.key==='ArrowUp') select(selected-1)
  if (event.key==='Enter') results.querySelector('[aria-selected="true"]')?.click()
})
document.addEventListener('keydown',event=>{
  if (event.isComposing || event.repeat || event.altKey) return
  const trigger = (event.ctrlKey || event.metaKey) && event.key.toLowerCase()==='k'
  if (trigger || (event.key==='/' && !document.querySelector('dialog[open]'))) {
    event.preventDefault()
    toggleSearch()
  }
})
