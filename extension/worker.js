const localize = (zh, en) => chrome.i18n?.getUILanguage()?.toLowerCase().startsWith("en") ? en : zh;
// Preserve the registered host ID when upgrading an existing browser profile.
const nativeHost = "com.cwarden.bridge";

// Runs only in the top-level document after a toolbar click. No storage.
function loginForm(href, credentials) {
  const valid = () => location.href === href && location.protocol === "https:" &&
    window.top === window && document.visibilityState === "visible";
  if (!valid()) return false;
  const visible = el => {
    const rect = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return el.isConnected && !el.disabled && !el.readOnly &&
      rect.width > 1 && rect.height > 1 && style.visibility === "visible" &&
      style.opacity !== "0" && !el.closest("[hidden],[inert],[aria-hidden=true]");
  };
  const inputs = [...document.querySelectorAll("input")].filter(visible);
  const passwords = inputs.filter(el => el.type === "password");
  if (passwords.length !== 1) return false;
  const password = passwords[0], form = password.form;
  const safe = () => valid() && visible(password) && password.type === "password" &&
    password.form === form && !password.autocomplete.includes("new-password") &&
    (!form || (new URL(form.action, href).origin === location.origin &&
      !form.querySelector("[formaction]")));
  if (!safe() || !credentials) return safe();
  const names = inputs.slice(0, inputs.indexOf(password)).filter(el =>
    el.form === form && ["email", "text", "tel"].includes(el.type) &&
    !el.autocomplete.includes("one-time-code"));
  const username = names.find(el => el.autocomplete.includes("username")) ?? names.at(-1);
  const set = (el, value) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };
  if (username && credentials.username) set(username, credentials.username);
  if (!safe()) return false;
  set(password, credentials.password);
  return true;
}

async function fill(tab) {
  const url = new URL(tab.url);
  if (url.protocol !== "https:" || url.username || url.password) throw Error();
  const tabId = tab.id;
  const [probe] = await chrome.scripting.executeScript({
    target: {tabId}, func: loginForm, args: [url.href, null]
  });
  if (!probe?.result || !probe.documentId || probe.frameId !== 0) throw Error();
  const answer = await chrome.runtime.sendNativeMessage(nativeHost, {origin: url.origin, page: url.href});
  if (answer?.origin !== url.origin || !answer.password) throw Error();
  const now = await chrome.tabs.get(tabId);
  if (!now.active || now.url !== url.href) throw Error();
  const [done] = await chrome.scripting.executeScript({
    target: {tabId, documentIds: [probe.documentId]}, func: loginForm, args: [url.href, answer]
  });
  if (!done?.result) throw Error();
}

// A toolbar gesture grants activeTab for this tab. Keep the picker bound to
// one document and URL, even if the service worker goes idle.
async function openPicker(tab) {
  const {pattern,id}=site(tab.url);
  const persistent=await registeredSite(id,pattern);
  const [probe]=await chrome.scripting.executeScript({
    target:{tabId:tab.id},func:loginForm,args:[tab.url,null]
  });
  if (!probe?.result || probe.frameId!==0 || !probe.documentId) throw Error();
  const target={tabId:tab.id,documentIds:[probe.documentId]};
  await chrome.scripting.executeScript({target,files:["fields.js"]});
  const [opened]=await chrome.scripting.executeScript({
    target, args:[tab.url,persistent],
    func:(url,persist)=>location.href===url && globalThis.bloodwardenFields?.open(url,persist)
  });
  return opened?.result===true;
}

chrome.action.onClicked.addListener(async tab => {
  const tabId = tab.id;
  const status = (text, title) => Promise.all([
    chrome.action.setBadgeText({tabId, text}),
    chrome.action.setTitle({tabId, title})
  ]).catch(() => {});
  try {
    if (await openPicker(tab)) {
      await status("",localize("在欄位選擇登入資料，右鍵可在此網站持續啟用","Choose a login. Right-click to enable on this site."));
      return;
    }
    await status("…", localize("請在 Bloodwarden 確認網站與帳號","Confirm the site and login in Bloodwarden"));
    await fill(tab);
    await status("✓", localize("已填入，請自行確認後送出","Filled. Review before submitting."));
  } catch {
    await status("!", localize("未填入。請檢查 HTTPS 登入欄、桌面連線與解鎖狀態","Could not fill. Check the HTTPS form, desktop connection and vault lock."));
  }
});

// One explicit gesture arms the top page for a single WebAuthn operation.
// MAIN world is untrusted. The worker supplies the origin from chrome.tabs.
function armPasskey(href, eventName) {
  const valid = () => window.top === window && isSecureContext &&
    location.href === href && document.visibilityState === "visible";
  const api = navigator.credentials;
  const marker = Symbol.for("Bloodwarden.pending");
  if (!valid() || !api || api[marker]) return null;
  const encode = value => {
    const bytes = ArrayBuffer.isView(value)
      ? new Uint8Array(value.buffer, value.byteOffset, value.byteLength)
      : new Uint8Array(value);
    if (!bytes.length || bytes.length > 1024) throw new TypeError("Invalid buffer");
    return btoa(String.fromCharCode(...bytes)).replaceAll("+","-").replaceAll("/","_").replace(/=+$/, "");
  };
  const decode = text => Uint8Array.from(atob(text.replaceAll("-","+").replaceAll("_","/")), x=>x.charCodeAt(0)).buffer;
  function object(proto, values) {
    return Object.create(proto, Object.fromEntries(Object.entries(values).map(([key,value]) =>
      [key, {value, enumerable:true}])));
  }
  async function credential(create, result, props) {
    const {id, clientDataJSON, authenticatorData, attestationObject, publicPoint, signature, userHandle} = result;
    const fields = {clientDataJSON, authenticatorData};
    const base = {clientDataJSON:decode(clientDataJSON)};
    let response;
    if (create) {
      const key = await crypto.subtle.importKey("raw", decode(publicPoint),
        { name:"ECDSA", namedCurve:"P-256" }, true, ["verify"]);
      const publicKey = await crypto.subtle.exportKey("spki", key);
      Object.assign(fields, {attestationObject, transports:["internal"], publicKey:encode(publicKey), publicKeyAlgorithm:-7});
      response = object(AuthenticatorAttestationResponse.prototype, {...base,
        attestationObject:decode(attestationObject), getAuthenticatorData:()=>decode(authenticatorData),
        getPublicKey:()=>publicKey, getPublicKeyAlgorithm:()=>-7, getTransports:()=>["internal"]});
    } else {
      Object.assign(fields, {signature, userHandle:userHandle || null});
      response = object(AuthenticatorAssertionResponse.prototype, {...base,
        authenticatorData:decode(authenticatorData), signature:decode(signature),
        userHandle:userHandle ? decode(userHandle) : null});
    }
    const meta = {id, type:"public-key", authenticatorAttachment:"platform"};
    const extensions = create && props ? {credProps:{rk:true}} : {};
    return object(PublicKeyCredential.prototype, {...meta, rawId:decode(id), response,
      getClientExtensionResults:()=>extensions,
      toJSON:()=>({...meta, rawId:id, response:fields, clientExtensionResults:extensions})});
  }
  return new Promise(probe => {
    api[marker] = true;
    const restore = [];
    const reset = () => {
      clearTimeout(timer);
      for (const undo of restore) undo();
    };
    const timer = setTimeout(()=>{reset(); delete api[marker]; probe(null);}, 60000);
    for (const method of ["get","create"]) {
      const old = api[method], own = Object.getOwnPropertyDescriptor(api,method);
      const create = method === "create";
      async function once(options) {
        const pk = options?.publicKey;
        if (!pk || !valid() || api[method] !== once || options.mediation === "conditional" ||
            pk.authenticatorSelection?.authenticatorAttachment === "cross-platform" ||
            pk.attestation === "enterprise" || pk.extensions?.prf || pk.extensions?.largeBlob ||
            pk.extensions?.appid || pk.extensions?.payment || pk.extensions?.enforceCredentialProtectionPolicy)
          return old.call(this,options);
        reset();
        const signal = options.signal;
        try {
          signal?.throwIfAborted();
          const list = (create ? pk.excludeCredentials : pk.allowCredentials) ?? [];
          const request = {create, challenge:encode(pk.challenge), ids:list.map(x=>encode(x.id)),
            rp:(create ? pk.rp.id : pk.rpId) ?? location.hostname};
          if (create) Object.assign(request, {username:pk.user.name, display:pk.user.displayName,
            handle:encode(pk.user.id), algorithms:pk.pubKeyCredParams.filter(x=>x.type === "public-key").map(x=>x.alg)});
          const answer = await new Promise((resolve,reject)=>{
            const cancel = () => finish(null);
            const receive = e => finish(e.detail);
            function finish(value) {
              clearTimeout(timeout);
              signal?.removeEventListener("abort", cancel);
              window.removeEventListener(eventName,receive);
              if (valid() && value) resolve(value);
              else reject(signal?.reason ?? new DOMException("Bloodwarden cancelled", "NotAllowedError"));
            }
            const timeout = setTimeout(cancel, Math.min(pk.timeout || 95000,95000));
            signal?.addEventListener("abort",cancel,{once:true});
            window.addEventListener(eventName,receive,{once:true});
            probe(request);
          });
          return await credential(create,answer,pk.extensions?.credProps);
        } finally {
          delete api[marker];
          probe(null);
        }
      }
      api[method] = once;
      restore.push(()=>{
        if (api[method] !== once) return;
        if (own) Object.defineProperty(api,method,own);
        else delete api[method];
      });
    }
  });
}

async function passkey(tab) {
  const url = new URL(tab.url);
  if (url.protocol !== "https:" || url.username || url.password || !tab.active) throw Error();
  const tabId = tab.id;
  const name = "bloodwarden-" + crypto.randomUUID();
  const [probe] = await chrome.scripting.executeScript({
    target:{tabId}, world:"MAIN", func:armPasskey, args:[url.href,name]
  });
  if (!probe?.documentId || probe.frameId !== 0 || !probe.result) throw Error();
  async function check() {
    const current = await chrome.tabs.get(tabId);
    if (!current.active || current.url !== url.href) throw Error();
  }
  let value = null;
  try {
    await check();
    if (typeof probe.result.create !== "boolean" || JSON.stringify(probe.result).length > 60000) throw Error();
    const answer = await chrome.runtime.sendNativeMessage(nativeHost,
      {origin:url.origin, passkey:probe.result});
    await check();
    if (answer?.origin !== url.origin || !answer.credential?.id) throw Error();
    value = answer.credential;
  } finally {
    await chrome.scripting.executeScript({
      target:{tabId, documentIds:[probe.documentId]}, world:"MAIN",
      func:(name,detail)=>{ window.dispatchEvent(new CustomEvent(name,{detail})); },
      args:[name,value]
    });
  }
}

if (chrome.contextMenus) {
  chrome.runtime.onStartup.addListener(()=>syncSites().catch(()=>{}));
  chrome.permissions.onAdded.addListener(({origins})=>{
    if (origins?.length) syncSites(true).catch(()=>{});
  });
  chrome.runtime.onInstalled.addListener(()=>{
    syncSites(true).then(async enabled=>{
      const suggested=await (await fetch(chrome.runtime.getURL("suggested-sites.json"))).json();
      if (suggested.some(host=>!enabled.includes(host))) await chrome.runtime.openOptionsPage();
    }).catch(()=>{});
    for(const [id,title] of [["fields-on",localize("在此網站啟用欄位填入與儲存提示","Enable inline fill and save prompts on this site")],["fields-off",localize("在此網站停用欄位填入與儲存提示","Disable inline fill and save prompts on this site")]]){
      chrome.contextMenus.create({id,title,contexts:["page","link","selection","editable","action"],documentUrlPatterns:["https://*/*"]});
    }
    chrome.contextMenus.create({id:"passkey", title:localize("本頁使用 Bloodwarden 通行金鑰","Use a Bloodwarden passkey on this page"),
      contexts:["page","link","selection","editable","action"], documentUrlPatterns:["https://*/*"]});
  });
  chrome.contextMenus.onClicked.addListener(async (info,tab)=>{
    if (!tab || info.frameId > 0) return;
    const status = (text,title)=>Promise.all([
      chrome.action.setBadgeText({tabId:tab.id,text}), chrome.action.setTitle({tabId:tab.id,title})
    ]).catch(()=>{});
    if (info.menuItemId === "fields-on" || info.menuItemId === "fields-off") {
      const enable=info.menuItemId==="fields-on";
      try {
        await siteAccess(tab,enable);
        await status(enable?"ON":"",localize("欄位填入與儲存提示已"+(enable?"啟用":"停用"),enable?"Inline fill and save prompts enabled":"Inline fill and save prompts disabled"));
      } catch {
        await status("!",localize("未變更欄位設定，請檢查此網站的存取權限","Check site access permissions and try again."));
      }
      return;
    }
    if(info.menuItemId!=="passkey")return;
    await status("PK",localize("請在 60 秒內啟動網站的通行金鑰登入或註冊","Start passkey sign-in or registration within 60 seconds."));
    try {
      await passkey(tab);
      await status("✓",localize("已回覆網站，請確認網站結果","Response sent. Check the result on the site."));
    } catch {
      await status("!",localize("通行金鑰未完成，請確認連線後再試","Passkey request incomplete. Check the connection and try again."));
    }
  });
}

// Only the context menu and options page request persistent site access.
// Chrome match patterns scope access by host. Vault matching also checks the port.
function site(url) {
  const u = new URL(url);
  if (u.protocol !== "https:" || u.username || u.password || !u.hostname || u.hostname.includes("*")) throw Error();
  return {pattern:"https://"+u.hostname+"/*", id:"cw-"+u.hostname, origin:u.origin};
}
// Restore only explicit HTTPS host grants. Never expand wildcard permissions
// into an implicit instruction to monitor every site.
let syncQueue=Promise.resolve();
function syncSites(attach=false) {
  const work=syncQueue.then(async()=>{
    const {origins=[]}=await chrome.permissions.getAll();
    const desired=new Map();
    for(const pattern of origins){
      if(!/^https:\/\/[^/*]+\/\*$/.test(pattern))continue;
      const rule=site(pattern);
      if(rule.pattern===pattern)desired.set(rule.id,pattern);
    }
    const known=await chrome.scripting.getRegisteredContentScripts();
    const stale=known.filter(s=>s.id.startsWith("cw-")&&!desired.has(s.id));
    if(stale.length)await revokeSites(stale.flatMap(s=>s.matches));
    const existing=new Set(known.map(s=>s.id));
    const missing=[...desired].filter(([id])=>!existing.has(id));
    if(missing.length)await chrome.scripting.registerContentScripts(missing.map(([id,pattern])=>({
      id,js:["fields.js"],matches:[pattern],allFrames:false,persistAcrossSessions:true,runAt:"document_idle"
    })));
    if(attach && desired.size){
      const pages=await chrome.tabs.query({url:[...desired.values()]});
      await Promise.allSettled(pages.map(async tab=>{
        if(!tab.url || !desired.has(site(tab.url).id))return;
        // A tab may navigate between query and injection. Pin to its document.
        const [probe]=await chrome.scripting.executeScript({target:{tabId:tab.id},
          func:url=>location.href===url,args:[tab.url]});
        if(!probe?.result || !probe.documentId || probe.frameId!==0)return;
        const target={tabId:tab.id,documentIds:[probe.documentId]};
        await chrome.scripting.executeScript({target,files:["fields.js"]});
        await chrome.scripting.executeScript({target,func:()=>{
          if(globalThis.bloodwardenFields)globalThis.bloodwardenFields.temporary=null;
        }});
      }));
    }
    return [...desired.values()].map(pattern=>new URL(pattern).hostname);
  });
  syncQueue=work.catch(()=>{});
  return work;
}
async function siteAccess(tab,enable) {
  const {pattern} = site(tab.url);
  const origins = [pattern];
  if (!enable) {
    await chrome.permissions.remove({origins});
    await syncSites();
    return;
  }
  if (!await chrome.permissions.request({origins})) throw Error();
  await syncSites();
  const now = await chrome.tabs.get(tab.id);
  if (now.active && now.url === tab.url) {
    await chrome.scripting.executeScript({target:{tabId:tab.id},files:["fields.js"]});
    await chrome.scripting.executeScript({target:{tabId:tab.id},args:[tab.url],
      func:url=>location.href===url && globalThis.bloodwardenFields?.open(url,true)});
  }
}
async function revokeSites(origins) {
  const scripts = await chrome.scripting.getRegisteredContentScripts();
  for (const {id,matches} of scripts) {
    if (!id.startsWith("cw-") || !origins.includes(matches[0])) continue;
    await chrome.scripting.unregisterContentScripts({ids:[id]}).catch(()=>{});
    const tabs = await chrome.tabs.query({});
    await Promise.all(tabs.map(t=>chrome.tabs.sendMessage(t.id,{disable:matches[0]}).catch(()=>{})));
  }
}
async function registeredSite(id,pattern) {
  const scripts=await chrome.scripting.getRegisteredContentScripts({ids:[id]});
  return scripts.some(s=>s.matches.includes(pattern)) &&
    await chrome.permissions.contains({origins:[pattern]});
}

async function fieldRequest(message,sender) {
  if (!sender.tab || sender.id !== chrome.runtime.id || sender.frameId!==0 ||
      !sender.documentId) throw Error();
  if (!sender.tab.active || sender.documentLifecycle!=="active") throw Error("inactive");
  const {origin,pattern,id}=site(sender.url);
  if (origin!==sender.origin || sender.url!==sender.tab.url) throw Error("pageChanged");
  async function enabled() {
    if (await registeredSite(id,pattern)) return true;
    if (!message.temporary || message.kind==="save") return false;
    const [proof]=await chrome.scripting.executeScript({
      target:{tabId:sender.tab.id,documentIds:[sender.documentId]},
      args:[sender.url],
      func:url=>window===top && location.href===url && globalThis.bloodwardenFields?.temporary===url
    });
    return proof?.frameId===0 && proof.documentId===sender.documentId && proof.result===true;
  }
  if (!await enabled()) throw Error("siteAccess");
  if (message.kind==="save") {
    const {username,password,change}=message;
    if (typeof username!=="string" || typeof password!=="string" || !password ||
        password.length>8192 || username.length>320 || (!username&&!change)) throw Error();
    const reply=await chrome.runtime.sendNativeMessage(nativeHost,
      {origin,page:sender.url,save:{username,password,change:change===true}});
    return {pending:reply?.pending===true};
  }
  if (!["list","pick","resume","fill"].includes(message.kind)) throw Error();
  const current=async()=>{
    const tab=await chrome.tabs.get(sender.tab.id);
    if (!tab.active) throw Error("inactive");
    if (tab.url!==sender.url) throw Error("pageChanged");
    if (!await enabled()) throw Error("siteAccess");
  };
  await current();
  const request={origin,page:sender.url};
  if (message.kind!=="fill") {
    request.inline={action:message.kind,document:sender.documentId};
    if (message.kind==="pick" || message.kind==="resume") {
      if (!/^[a-f0-9-]{36}$/i.test(message.token)) throw Error();
      request.inline.token=message.token;
    }
  }
  const answer=await chrome.runtime.sendNativeMessage(nativeHost,request);
  await current();
  if (answer?.origin!==origin) throw Error();
  if (["locked","busy","expired"].includes(answer.status)) return {status:answer.status};
  if (message.kind==="list") {
    if (answer.status!=="ok" || !Array.isArray(answer.rows)) throw Error();
    return {status:"ok",more:!!answer.more,rows:answer.rows.map(({token,username,title,favorite})=>
      ({token,username,title,favorite}))};
  }
  if (!answer.password) throw Error();
  // The runtime response is delivered only to the original content script.
  return {username:answer.username,password:answer.password};
}
if (chrome.runtime.onMessage) {
  chrome.permissions.onRemoved.addListener(({origins})=>{if(origins) syncSites().catch(()=>{});});
  chrome.runtime.onMessage.addListener((message,sender,reply)=>{
    if(message?.kind==="sites" && sender.id===chrome.runtime.id &&
       sender.url===chrome.runtime.getURL("sites.html")){
      syncSites(true).then(reply,()=>reply(null));
      return true;
    }
    if (!["fill","save","list","pick","resume"].includes(message?.kind)) return;
    fieldRequest(message,sender).then(reply,error=>{
      const status=error?.message;
      reply(message.kind!=="save" && ["inactive","pageChanged","siteAccess"].includes(status)
        ? {status} : null);
    });
    return true;
  });
}
