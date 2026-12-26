// Run with node --test tests/worker.test.cjs. Only synthetic fields and credentials.
const fs = require("node:fs");
const vm = require("node:vm");
const test = require("node:test");
const assert = require("node:assert/strict");
const manifest = require("../extension/manifest.json");
const source = fs.readFileSync(require.resolve("../extension/worker.js"), "utf8");
const href = "https://login.example.test/login";
const tab = { id: 1, url: href, active: true };

function fixture() {
  class Input {
    constructor(type) {
      Object.assign(this, {type, autocomplete:"", isConnected:true, form,
        _value:"", getBoundingClientRect:()=>({width:200,height:30}), closest:()=>false});
    }
    set value(x) { this._value = x; }
    get value() { return this._value; }
    dispatchEvent() {}
  }
  const form = {action: href, querySelector:()=>null};
  const name = new Input("text"), password = new Input("password");
  const state = { name, password, form, inputs:[name, password], requested:0, script:0,
    current:{...tab}, location:new URL(href) };
  const window = {}; window.top = window;
  const chrome = {
    action:{onClicked:{addListener() {}}},
    tabs:{get:async()=>state.current},
    scripting:{executeScript:async({func,target,args})=>{
      if (state.script++) assert.equal(target.documentIds[0], "original");
      return [{frameId:0,documentId:"original",result:func(...args)}];
    }},
    runtime:{sendNativeMessage:async(host, request)=>{
      assert.equal(host, "com.cwarden.bridge");
      assert.deepEqual(Object.keys(request), ["origin"]);
      state.requested++;
      state.beforeReply?.();
      return { origin:request.origin, username:"alice", password:"fixture" };
    }}
  };
  const context = vm.createContext({chrome, URL, Event, window, location:state.location,
    HTMLInputElement:Input, getComputedStyle:()=>({visibility:"visible",opacity:"1"}),
    document:{visibilityState:"visible",querySelectorAll:()=>state.inputs}});
  vm.runInContext(source, context);
  state.fill=()=>context.fill(tab);
  return state;
}
test("manifest identity and click-only permissions", ()=>{
  const id=require("node:crypto").createHash("sha256").update(Buffer.from(manifest.key,"base64"))
    .digest("hex").slice(0,32).replace(/./g,x=>String.fromCharCode(97+parseInt(x,16)));
  assert.equal(id,"cfpfkfdmecmlkcefnlmkfcpjdafnlcki");
  assert.deepEqual(manifest.permissions,["activeTab","scripting","nativeMessaging","contextMenus"]);
  assert.equal(manifest.host_permissions,undefined);
});
test("fills only the probed document",async()=>{
  const f=fixture(); await f.fill();
  assert.equal(f.name.value,"alice"); assert.equal(f.password.value,"fixture");
  assert.equal(f.requested,1); assert.equal(f.script,2);
});
test("rejects ambiguous, cross-origin or registration forms before requesting",async()=>{
  for (const change of [
    f=>f.inputs.push(f.password), f=>f.password.autocomplete="new-password",
    f=>f.form.action="https://other.test", f=>f.password.disabled=true
  ]) {
    const f=fixture(); change(f); await assert.rejects(f.fill());
    assert.equal(f.requested,0);
  }
});
test("rechecks tab, form and URL after consent",async()=>{
  for (const change of [
    f=>f.current.active=false, f=>f.location.pathname="/other",
    f=>f.form.action="https://other.test", f=>f.password.type="text"
  ]) {
    const f=fixture(); f.beforeReply=()=>change(f); await assert.rejects(f.fill());
    assert.equal(f.requested,1); assert.equal(f.password.value,"");
  }
});

test("Passkey origin is from Chrome and delivery is pinned to the original document",async()=>{
  for (const scenario of ["ok","subframe","switch","navigation","badOrigin","http","cancel"]) {
    let received, delivered;
    const current={...tab};
    const chrome={
      action:{onClicked:{addListener(){}}},
      tabs:{get:async()=>current},
      scripting:{executeScript:async({func,world,target,args})=>{
        assert.equal(world,"MAIN");
        if (func.name==="armPasskey") {
          assert.equal(target.tabId,tab.id);
          return [{frameId:scenario==="subframe" ? 3 : 0,documentId:"pinned",
            result:{create:false,rp:"example.test",challenge:"fake"}}];
        }
        assert.equal(target.documentIds[0],"pinned");
        delivered=args[1];
        return [{result:null}];
      }},
      runtime:{sendNativeMessage:async(host,request)=>{
        assert.equal(host,"com.cwarden.bridge");
        received=request;
        if (scenario==="switch") current.active=false;
        if (scenario==="navigation") current.url+="?redirect";
        if (scenario==="cancel") return {};
        return {origin:scenario==="badOrigin"?"https://elsewhere.test":request.origin,credential:{id:"synthetic"}};
      }}
    };
    const context=vm.createContext({chrome,URL,crypto:require("node:crypto")});
    vm.runInContext(source,context);
    const promise=context.passkey(scenario==="http"?{...tab,url:"http://login.example.test/"}:tab);
    if (scenario==="ok") {
      await promise;
      assert.equal(received.origin,new URL(href).origin);
      assert.equal(delivered.id,"synthetic");
    } else {
      await assert.rejects(promise);
      assert(!delivered);
      if (scenario==="subframe"||scenario==="http") assert(!received);
    }
  }
});

test("field permissions and messaging stay on the selected HTTPS site",async()=>{
  const grants=new Set(),scripts=new Map(),calls=[];
  let requests=0, injection=0;
  const chrome={
    action:{onClicked:{addListener(){}}},
    tabs:{get:async()=>tab,query:async()=>[]},
    permissions:{
      request:async({origins})=>{calls.push(...origins);grants.add(origins[0]);return true;},
      remove:async({origins})=>grants.delete(origins[0]),
      contains:async({origins})=>grants.has(origins[0])
    },
    scripting:{
      getRegisteredContentScripts:async filter=>filter?[...scripts.values()].filter(x=>filter.ids.includes(x.id)):[...scripts.values()],
      registerContentScripts:async entries=>entries.forEach(entry=>scripts.set(entry.id,entry)),
      unregisterContentScripts:async({ids})=>ids.forEach(id=>scripts.delete(id)),
      executeScript:async({files,target})=>{assert.equal(files[0],"fields.js");assert.equal(target.tabId,1);injection++;}
    },
    runtime:{id:"unit",sendNativeMessage:async(host,data)=>{
      requests++;assert.equal(data.origin,new URL(href).origin);
      if(data.save)return {pending:true,password:"not-to-be-returned"};
      if(data.inline?.action==="list"){
        assert.equal(data.inline.document,"abc");
        return {origin:data.origin,status:"ok",password:"private",rows:[
          {token:"00000000-0000-4000-a000-000000000001",username:"a",title:"Example",password:"private",id:"internal"}
        ]};
      }
      return {origin:data.origin,username:"a",password:"fixture"};
    }}
  };
  const context=vm.createContext({chrome,URL});vm.runInContext(source,context);
  const sender={id:"unit",documentId:"abc",frameId:0,documentLifecycle:"active",tab,url:href,origin:new URL(href).origin};
  const fill=extra=>context.fieldRequest({kind:"fill"},{...sender,...extra});
  await assert.rejects(fill());
  await assert.rejects(context.siteAccess({...tab,url:"http://login.example.test"},true));
  await context.siteAccess(tab,true);
  assert.deepEqual(calls,["https://login.example.test/*"]);
  assert.equal(injection,1);
  assert.equal(scripts.size,1);
  for (const bad of [{frameId:1},{origin:"https://other.test"},{documentId:null},{id:"foreign"},
    {tab:{...tab,active:false}},{documentLifecycle:"prerender"},{url:href+"?switch"}])await assert.rejects(fill(bad));
  assert.equal(requests,0);
  assert.equal((await fill()).password,"fixture");
  const list=await context.fieldRequest({kind:"list"},sender);
  assert.equal(list.password,undefined);
  assert.deepEqual(Object.keys(list.rows[0]).sort(),["favorite","title","token","username"]);
  await assert.rejects(context.fieldRequest({kind:"pick",token:"invalid"},sender));
  const resume={kind:"resume",token:list.rows[0].token};
  await assert.rejects(context.fieldRequest({...resume,token:"bad"},sender));
  await assert.rejects(context.fieldRequest(resume,{...sender,frameId:1}));
  assert.equal((await context.fieldRequest(resume,sender)).password,"fixture");
  const result=await context.fieldRequest({kind:"save",password:"fixture",username:"a"},sender);
  assert.equal(result.pending,true);assert.equal(result.password,undefined);
  await context.siteAccess(tab,false);
  assert.equal(scripts.size,0);
  await assert.rejects(fill());
  await assert.rejects(context.fieldRequest(resume,sender));
  assert.equal(requests,4);
});
