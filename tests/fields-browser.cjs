// All test pages and form contents are synthetic. No external HTTP requests.
const {chromium}=require(process.env.BLOODWARDEN_PLAYWRIGHT||"playwright");
const fs=require("node:fs"),os=require("node:os"),path=require("node:path"),assert=require("node:assert/strict");
const ext=fs.mkdtempSync(path.join(os.tmpdir(),"cw-field-test-"));
const live=process.env.BLOODWARDEN_TRIAL==="1";
const browser=process.env.BLOODWARDEN_BROWSER || "msedge";
const origin="https://account.example.org";
const user="sample@example.org";
const html=`<meta charset="utf-8"><style>body{display:grid;place-items:center;font:16px Segoe UI;background:#eef2f6}form{padding:38px;width:340px;background:white;border-radius:16px}input,button{font:inherit;display:block;border:1px solid #cbd5e1;border-radius:8px;width:100%;height:44px;margin:6px 0 20px;padding:10px}button{background:#3061b4;color:white}h1{font-size:22px}</style>
<form method="post"><h1>Example</h1>電子郵件<input type=email autocomplete=username id=name>密碼<input type=password autocomplete=current-password id=pass><button>登入</button></form>
<script>document.querySelector("form").onsubmit=e=>e.preventDefault()</script>`;
(async()=>{
  fs.cpSync(path.resolve("extension"),ext,{recursive:true});
  const file=path.join(ext,"manifest.json");
  fs.writeFileSync(file,JSON.stringify({...JSON.parse(fs.readFileSync(file)),host_permissions:[origin+"/*"]}));
  if(live){
    const worker=path.join(ext,"worker.js");
    fs.writeFileSync(worker,fs.readFileSync(worker,"utf8").replaceAll("com.cwarden.bridge","com.cwarden.trial"));
  }
  if(!live){
    // Headless Chromium has no native foreground switch. Invoke the focus handler
    // in the isolated extension world, with the same DOM and message checks.
    const fields=path.join(ext,"fields.js");
    fs.writeFileSync(fields,fs.readFileSync(fields,"utf8").replace("let current=null;",
      "let current=null; globalThis.resumeTest=()=>current?.resume();"));
  }
  const ctx=await chromium.launchPersistentContext("",{channel:browser,headless:true,viewport:{width:700,height:480},ignoreDefaultArgs:["--disable-extensions"],
    args:browser==="chrome"?["--enable-unsafe-extension-debugging"]:["--disable-extensions-except="+ext,"--load-extension="+ext]});
  try{
    if(browser==="chrome")await (await ctx.browser().newBrowserCDPSession()).send("Extensions.loadUnpacked",{path:ext});
    const sw=ctx.serviceWorkers()[0]??await ctx.waitForEvent("serviceworker",{timeout:9000});
    await sw.evaluate(async url=>{
      await syncSites();
      await revokeSites([site(url).pattern]);
    },origin);
    await ctx.route("**/*",r=>r.fulfill({contentType:"text/html",body:html}));
    const page=await ctx.newPage();
    await page.goto(origin+"/");
    await sw.evaluate(async({url,live})=>{
      const tab=(await chrome.tabs.query({active:true})).find(t=>t.url===url);
      globalThis.requests=[];globalThis.nativeCalls=0;
      if(!live){
        chrome.runtime.sendNativeMessage=async(host,msg)=>{
          if(host!=="com.cwarden.bridge"||msg.origin!==new URL(url).origin)throw Error();
          const token="00000000-0000-4000-a000-000000000001";
          globalThis.nativeCalls++;
          if(msg.inline?.action==="list")return {origin:msg.origin,status:"ok",rows:[{token,title:"Fixture",username:"sample@example.org"}]};
          if(!msg.save && msg.inline?.token!==token)throw Error("Unexpected request");
          requests.push(msg);
          if(msg.save)return {pending:true};
          if(globalThis.hold)await new Promise(done=>globalThis.release=done);
          return {origin:msg.origin,username:"sample@example.org",password:"fixture-2"};
        };
      }
      if(!live && !await openPicker(tab))throw Error("Toolbar did not open the temporary picker");
    },{url:page.url(),live});
    const count=()=>sw.evaluate(()=>requests.length);
    if(!live){
      await page.waitForTimeout(500);
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Enter");
      await page.waitForFunction(()=>document.querySelector("#pass").value==="fixture-2",null,{timeout:3500});
      assert.equal(await page.inputValue("#name"),user);
      await page.fill("#pass","changed");
      await page.click("button");await page.waitForTimeout(200);
      assert.equal(await count(),1,"temporary access must not offer saves");
      await sw.evaluate(()=>{globalThis.requests=[]});
      console.log("Temporary inline picker passed without registered site scripts");
    }
    assert.deepEqual(await sw.evaluate(()=>syncSites(true)),["account.example.org"]);
    assert.deepEqual(await sw.evaluate(()=>syncSites()),["account.example.org"]);
    await page.reload();
    const submit=async pwd=>{
      await page.fill("#name",user);
      await page.fill("#pass",pwd);
      await page.click("button");
      await page.waitForTimeout(350);
    };
    async function inline(){
      await page.click("#pass");
      await page.waitForTimeout(450);
      if(!live)await page.screenshot({path:".build/fields-ux.png"});
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Enter");
    }
    if(live){
      console.log("Requesting desktop save");
      await submit("fixture-1");
      await page.waitForTimeout(14500);
      console.log("Requesting desktop update");
      await submit("fixture-2");
      await page.waitForTimeout(14500);
      console.log("Requesting inline fill");
    }
    await page.reload();await page.fill("#pass","");
    if(!live){
      await page.click("#name");await page.waitForTimeout(200);
      await page.keyboard.press("Escape");
      assert.equal(await count(),0);
    }
    await inline();
    await page.waitForFunction(()=>document.querySelector("#pass").value==="fixture-2",null,{timeout:live?32000:3000});
    assert.equal(await page.inputValue("#name"),user);
    if(live){console.log("PASS: Edge submitted -> desktop save -> update -> field button -> filled updated password");return;}
    await page.click("button");await page.waitForTimeout(150);assert.equal(await count(),1);
    await submit("fixture-3");assert.equal(await count(),2);
    assert(await sw.evaluate(()=>requests[1].save.password==="fixture-3"));
    await page.reload();await page.fill("#name",user);
    await page.evaluate(()=>{
      const old=document.querySelector("#pass");
      old.insertAdjacentHTML("afterend",'<input type=password autocomplete=new-password id=p2><input type=password autocomplete=new-password id=p3>');
    });
    await page.fill("#pass","fixture-3");await page.fill("#p2","fixture-4");await page.fill("#p3","mismatch");
    await page.click("button");await page.waitForTimeout(200);assert.equal(await count(),2);
    await page.fill("#p3","fixture-4");await page.press("#p3","Enter");await page.waitForTimeout(200);
    assert(await sw.evaluate(()=>requests[2]?.save.change && requests[2].save.password==="fixture-4"));
    await page.reload();await page.evaluate(()=>document.querySelector("form").action="https://other.test");
    await submit("blocked");assert.equal(await count(),3);
    await page.reload();
    await page.evaluate(()=>{document.querySelector("#pass").value="script"; document.querySelector("button").click()});
    await page.waitForTimeout(200);assert.equal(await count(),3);
    await page.fill("#pass","");await sw.evaluate(()=>{globalThis.hold=true});
    await inline();await page.waitForTimeout(200);
    await page.evaluate(()=>document.querySelector("form").action="https://other.test");
    await sw.evaluate(()=>release());
    await page.waitForTimeout(200);
    assert.equal(await page.inputValue("#pass"),"");
    await sw.evaluate(()=>{globalThis.hold=false});
    await page.reload();
    await page.click("#name");await page.waitForTimeout(350);
    const resume=()=>sw.evaluate(async url=>{
      const tab=(await chrome.tabs.query({active:true})).find(t=>t.url===url);
      await chrome.scripting.executeScript({target:{tabId:tab.id},func:()=>globalThis.resumeTest()});
    },page.url());
    await resume();
    assert.equal(await page.inputValue("#name"),user);
    assert.equal(await page.inputValue("#pass"),"fixture-2");
    assert.equal(await sw.evaluate(()=>requests.at(-1).inline.action),"resume");
    await page.reload();
    await page.click("#name");await page.waitForTimeout(350);
    await page.evaluate(()=>document.querySelector("form").action="https://other.test");
    await resume();
    assert.equal(await page.inputValue("#pass"),"");
    assert.equal(await count(),5);
    const before=await sw.evaluate(()=>nativeCalls);
    await page.reload();
    await page.waitForTimeout(450);
    await resume();
    assert.equal(await sw.evaluate(()=>nativeCalls),before,"no native calls before opening the picker");
    assert.equal(await page.inputValue("#pass"),"");
    await sw.evaluate(async url=>revokeSites([site(url).pattern]),page.url());
    await page.reload();
    await submit("revoked");assert.equal(await count(),5);
    console.log("PASS: inline, palette resume, save, change, confirm mismatch, script, form action swap, and revocation");
  }finally{await ctx.close();}
})().catch(error=>{console.error(error.message);process.exitCode=1}).finally(()=>fs.rmSync(ext,{recursive:true,force:true}));
