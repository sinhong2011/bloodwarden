// Optional end-to-end check. Run after the static build with Playwright Core
// and matching Chromium installed. This opens only the generated guides.
const {chromium} = require('playwright-core')
const {resolve} = require('node:path')
const {pathToFileURL} = require('node:url')
const {readFileSync} = require('node:fs')
const assert = require('node:assert/strict')
const root = resolve(__dirname, '../dist/docsite')
const url = name => pathToFileURL(resolve(root,name)).href
const guide = name => readFileSync(resolve(root,name),'utf8')

async function check(browser,width,height) {
  const page = await browser.newPage({
    viewport:{width,height},colorScheme:width===1280?'dark':'light',
    reducedMotion:width===360?'reduce':'no-preference',
  })
  const errors=[]
  page.setDefaultTimeout(4500)
  page.on('pageerror',err => errors.push(err.message))
  page.on('request',req => { if (!req.url().startsWith('file:')) errors.push(req.url()) })
  await page.addInitScript(() => {
    // Test the copy payload without touching the system clipboard.
    Object.defineProperty(navigator,'clipboard',{value:{writeText:async value=>{window.copied=value}}})
  })
  for (const prefix of ['', 'en/']) {
    const index = JSON.parse(guide(prefix+'search.json'))
    for (const item of index) {
      await page.goto(url(prefix+item.href))
      const result = await page.evaluate(()=>({
        overflow:document.documentElement.scrollWidth>innerWidth,
        brokenImages:[...document.images].filter(img => img.hasAttribute('src') && !img.naturalWidth).length,
        clipped: document.querySelector('main').getBoundingClientRect().right>innerWidth+1,
      }))
      assert.deepEqual(result,{overflow:false,brokenImages:0,clipped:false},prefix+item.href+' @ '+width)
    }
  }
  await page.goto(url('index.html'))
  await page.click('[data-copy=page]')
  assert.equal(await page.evaluate(()=>window.copied),guide('start.md'))
  await page.click('.zoom-trigger')
  assert.ok(await page.isVisible('#viewer'))
  await page.keyboard.press('Escape')
  assert.ok(!await page.isVisible('#viewer'))
  await page.click('#theme')
  const theme = await page.getAttribute('html','data-theme')
  await page.click('.locale')
  assert.equal(await page.getAttribute('html','lang'),'en')
  assert.equal(await page.getAttribute('html','data-theme'),theme)
  await page.keyboard.press('Control+k')
  const input=page.locator('#finder input')
  await input.fill('zzzz_nomatch_zzzz')
  assert.equal(await page.locator('#results a').count(),0)
  await input.fill('Ctrl+K')
  await input.press('ArrowDown')
  assert.equal(await input.getAttribute('aria-activedescendant'),'result-1')
  await input.press('ArrowUp')
  assert.equal(await input.getAttribute('aria-activedescendant'),'result-0')
  await input.fill('has:otp')
  await input.press('Enter')
  await page.waitForURL(/palette\.html#combine-filters/)
  assert.ok(!await page.isVisible('#finder'))
  await page.keyboard.press('/')
  await page.keyboard.press('Escape')
  assert.ok(!await page.isVisible('#finder'))
  if(width<=800) {
    await page.click('#menu')
    assert.ok(await page.isVisible('#drawer'))
    await page.keyboard.press('Escape')
    await page.click('#menu')
  }
  await page.click('#nav [href="build.html"]')
  await page.locator('[data-copy=code]').first().click()
  assert.match(await page.evaluate(()=>window.copied), /git clone https:\/\/github\.com\/sinhong2011\/bloodwarden/)
  if(width<=1100) await page.click('.mobile-toc summary')
  const toc = width<=1100 ? '.mobile-toc' : '.side'
  await page.locator(toc+' nav a').nth(1).click()
  await page.waitForURL(/build\.html#launch-the-app/)
  assert.ok(await page.locator('#launch-the-app').evaluate(el=>el.getBoundingClientRect().top>=56))
  await page.click('.pager a.prev')
  await page.waitForURL(/cli\.html$/)
  await page.click('.locale')
  await page.waitForURL(/docsite\/cli\.html$/)
  await page.keyboard.press('Control+k')
  await input.fill('cw list Example')
  await input.press('Enter')
  await page.waitForURL(u => decodeURIComponent(u.hash) === '#讀取使用者名稱')
  assert.ok(!await page.isVisible('#finder'))
  assert.deepEqual(errors,[])
  await page.close()
  console.log('Passed 20 guides and interactions at '+width+'×'+height)
}
;(async()=>{
  const browser=await chromium.launch({headless:true})
  try {
    for (const [width,height] of [[1440,920],[1280,880],[960,720],[390,850],[360,740]]) {
      await check(browser,width,height)
    }
  } finally { await browser.close() }
})().catch(error=>{console.error(error);process.exitCode=1})
