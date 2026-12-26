// Isolated, top-level, site opt-in only. Never persist form contents.
(() => {
  if (window!==top || !isSecureContext || location.protocol!=="https:" || globalThis.cwardenFields) return;
  const lifetime = new AbortController();
  const on = (node,event,fn) => node.addEventListener(event,fn,{capture:true,signal:lifetime.signal});
  globalThis.cwardenFields=true;
  const edited = new WeakSet();
  const available = () => !lifetime.signal.aborted && document.visibilityState==="visible" &&
    !location.username && !location.password;
  function visible(input) {
    if (!input.isConnected || input.disabled || input.readOnly ||
        input.closest("[hidden],[inert],[aria-hidden=true]")) return false;
    const box=input.getBoundingClientRect(), css=getComputedStyle(input);
    return box.width>8 && box.height>8 && css.visibility==="visible" && css.opacity!=="0";
  }
  function fields(form) {
    if (!available() || !form?.isConnected || form.ownerDocument!==document ||
        new URL(form.action,location.href).origin!==location.origin ||
        (form.target && form.target!=="_self") ||
        [...form.elements].some(x=>x.hasAttribute("formaction")||x.hasAttribute("formtarget"))) return;
    const inputs=[...form.elements].filter(x=>x instanceof HTMLInputElement && visible(x));
    const secrets=inputs.filter(x=>x.type==="password" && !x.autocomplete.includes("one-time-code"));
    if (!secrets.length || secrets.length>3) return;
    const names=inputs.slice(0,inputs.indexOf(secrets[0])).filter(x=>
      ["email","text","tel"].includes(x.type) && !x.autocomplete.includes("one-time-code"));
    const name=names.find(x=>x.autocomplete.includes("username")) ??
      names.find(x=>x.type==="email") ?? names.at(-1);
    const fresh=secrets.filter(x=>x.autocomplete.includes("new-password"));
    const current=secrets.filter(x=>x.autocomplete.includes("current-password"));
    const password = current.length===1 && current.length+fresh.length===secrets.length ? current[0] :
      secrets.length===1 && !fresh.length ? secrets[0] : null;
    return {name,password,secrets,fresh};
  }

  let lastSent=0;
  function offer(form) {
    const group=fields(form);
    if (!group || Date.now()-lastSent<1200) return;
    const {name,password,secrets,fresh}=group;
    const proposed=fresh.length?fresh:secrets;
    if (!proposed.some(x=>edited.has(x)) || proposed.some(x=>!x.value || x.value!==proposed[0].value)) return;
    const change=!!(fresh.length && password);
    const username=name?.value.trim() || "";
    if (!username && !change) return;
    lastSent=Date.now();
    proposed.forEach(x=>edited.delete(x));
    chrome.runtime.sendMessage({kind:"save",username,password:proposed[0].value,change}).catch(()=>{});
  }
  let gesture=null;
  function attempted(form) { if (form) gesture={form,time:performance.now()}; }
  on(document,"input",e=>{
    if(e.isTrusted && e.target instanceof HTMLInputElement && e.target.type==="password")edited.add(e.target);
  });
  on(document,"submit",e=>{
    if(e.isTrusted && gesture?.form===e.target && performance.now()-gesture.time<1500)offer(e.target);
  });
  on(document,"click",e=>{
    const el=e.target.closest?.("button,input[type=submit],input[type=image]");
    if(!e.isTrusted || !el?.form || el.disabled || el.type==="reset") return;
    if(el.type==="button"){
      const label=(el.textContent || el.getAttribute("aria-label") || "").trim();
      if(/^(sign ?(in|up)|log ?in|register|create account|save|change password|update password|登入|註冊|變更密碼|更新密碼)$/i.test(label) && el.form.matches(":valid"))offer(el.form);
    }else attempted(el.form);
  });


  let current=null;
  function hide(){
    current?.host.remove();
    current=null;
  }
  function show(input){
    if (current?.input===input) return;
    hide();
    const form=input.form;
    const group=fields(form);
    if(!group?.password || (group.name!==input && group.password!==input))return;
    const {name,password}=group;
    const href=location.href;
    const host=document.createElement("div");
    host.style.cssText="all:initial!important;position:fixed!important;z-index:2147483647!important;width:26px!important;height:26px!important;";
    const root=host.attachShadow({mode:"closed"});
    const css=document.createElement("style");
    css.textContent=`
      *{box-sizing:border-box;font:13px/1.45 "Segoe UI","Microsoft JhengHei",sans-serif}
      button{padding:0;cursor:pointer;display:grid;place-items:center;background:#23272e;
        width:26px;height:26px;border:1px solid #475364;border-radius:7px;color:#86b9fb}
      button:hover,button:focus-visible{background:#2c4468;outline:2px solid #78aef2;outline-offset:1px}
      button:disabled{opacity:.8}
      aside{position:fixed;padding:12px 14px;background:#1b1e24;color:#d4d8df;border:1px solid #343941;
        border-radius:10px;width:min(290px,94vw);box-shadow:0 8px 28px #0004;pointer-events:none}
      b{display:block;color:#90bdf5;font-weight:600;margin-bottom:3px}
      small{display:block;margin-top:5px;font-size:12px;color:#aab4c2;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
    `;
    const key=document.createElement("button");
    key.type="button";key.setAttribute("aria-label","使用 Cwarden 填入帳號與密碼");
    key.innerHTML='<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M14 14a6 6 0 1 0-4-4L3 17v4h4v-3h3v-2z"/><circle cx="16.5" cy="7.5" r="1"/></svg>';
    const card=document.createElement("aside"),heading=document.createElement("b"),text=document.createElement("span"),site=document.createElement("small");
    heading.textContent="Cwarden";site.textContent=location.host;card.hidden=true;
    card.setAttribute("role","status");card.append(heading,text,site);
    root.append(css,key,card);document.documentElement.append(host);
    const state=current={input,host};
    function valid(){
      if(current!==state || href!==location.href || !host.isConnected)return false;
      const now=fields(form);
      return now?.password===password && now.name===name;
    }
    function place(){
      if(current!==state)return;
      const rect=input.getBoundingClientRect();
      if(!valid() || rect.width<81 || rect.height<24 || rect.bottom<=0 || rect.top>=innerHeight){hide();return;}
      host.style.setProperty("left",Math.round(rect.right-34)+"px","important");
      host.style.setProperty("top",Math.round(rect.top+(rect.height-26)/2)+"px","important");
      if(!card.hidden){
        const side=rect.right+card.offsetWidth+16<=innerWidth;
        const above=rect.top>card.offsetHeight+12;
        card.style.left=(side?rect.right+8:Math.max(6,Math.min(innerWidth-card.offsetWidth-6,rect.right-card.offsetWidth)))+"px";
        card.style.top=(side?Math.max(6,Math.min(innerHeight-card.offsetHeight-6,rect.top)):
          above?rect.top-card.offsetHeight-6:rect.bottom+6)+"px";
      }
    }
    state.place=place;
    function status(message){text.textContent=message;card.hidden=false;place();}
    key.onpointerdown=e=>e.preventDefault();
    key.onmouseenter=()=>{if(!key.disabled)status("點選或按 Alt + ↓，在桌面選擇帳號");};
    key.onmouseleave=()=>{if(!key.disabled)card.hidden=true;};
    key.onfocus=key.onmouseenter;
    key.onblur=key.onmouseleave;
    async function fill(){
      if(!valid() || key.disabled)return;
      const oldName=name?.value;
      let changed=false;
      const changedByUser=event=>{if(event.isTrusted && (event.target===name || event.target===password)) changed=true;};
      document.addEventListener("input",changedByUser,true);
      key.disabled=true;
      status("請在桌面選擇帳號並確認填入");
      const answer=await chrome.runtime.sendMessage({kind:"fill"}).catch(()=>null);
      document.removeEventListener("input",changedByUser,true);
      if(!valid() || changed){if(current===state)hide();return;}
      if(!answer?.password){
        status("未填入。請確認 Cwarden 已解鎖且已啟用瀏覽器連線。");
        setTimeout(()=>{if(current===state)hide();},4000);
        return;
      }
      if(name?.value!==oldName){hide();return;}
      const set=(el,value)=>{
        edited.delete(el);
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(el,value);
        el.dispatchEvent(new Event("input",{bubbles:true}));
        el.dispatchEvent(new Event("change",{bubbles:true}));
      };
      if(name && answer.username)set(name,answer.username);
      if(valid() && (!name || !answer.username || name.value===answer.username)){
        set(password,answer.password);
      }
      hide();
    }
    state.fill=fill;
    key.onclick=e=>{if(e.isTrusted)fill();};
    place();
  }
  on(document,"focusin",e=>{
    if(e.target===current?.host)return;
    if(e.target instanceof HTMLInputElement)show(e.target);else hide();
  });
  on(document,"pointerdown",e=>{
    if(e.target!==current?.host && e.target!==current?.input)hide();
  });
  on(document,"keydown",e=>{
    if(!e.isTrusted)return;
    if(e.key==="Enter" && e.target.form)attempted(e.target.form);
    if(e.key==="Escape"){hide();return;}
    if(e.altKey && e.code==="ArrowDown" && current?.input===e.target){
      e.preventDefault();current.fill();
    }
  });
  on(window,"scroll",()=>current?.place());
  on(window,"resize",()=>current?.place());
  on(window,"pagehide",hide);
  const observer=new MutationObserver(()=>{if(current&&!current.input.isConnected)hide();});
  observer.observe(document.documentElement,{childList:true,subtree:true});
  const stop=message=>{
    if(message?.disable!=="https://"+location.hostname+"/*")return;
    observer.disconnect();lifetime.abort();hide();chrome.runtime.onMessage.removeListener(stop);
    delete globalThis.cwardenFields;
  };
  chrome.runtime.onMessage.addListener(stop);
  if(document.activeElement instanceof HTMLInputElement)show(document.activeElement);
})();
