// Isolated top frame. Save prompts require persistent site opt-in.
(() => {
  if (window!==top || !isSecureContext || location.protocol!=="https:" || globalThis.bloodwardenFields) return;
  const lifetime = new AbortController();
  const on = (node,event,fn) => node.addEventListener(event,fn,{capture:true,signal:lifetime.signal});
  const picker=globalThis.bloodwardenFields={temporary:null,open(url,persistent){
    if (!available() || location.href!==url) return false;
    picker.temporary=persistent?null:url;
    const groups=[...document.forms].map(fields).filter(g=>g?.password);
    if (groups.length!==1) return false;
    const {name,password}=groups[0];
    const input=document.activeElement===password?password:name||password;
    hide();
    input.focus();
    show(input);
    if (!current) return false;
    current.open();
    return true;
  }};
  function request(message){
    return chrome.runtime.sendMessage({...message,temporary:!!picker.temporary}).catch(()=>null);
  }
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
    if(picker.temporary)return;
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


  const en=chrome.i18n.getUILanguage().toLowerCase().startsWith("en");
  const t=(zh,english)=>en?english:zh;
  let current=null;
  function hide(){
    if(!current)return;
    clearTimeout(current.timer);
    current.host.remove();
    current=null;
  }
  function show(input){
    if (current?.input===input)return;
    hide();
    const form=input.form, group=fields(form);
    if (!group?.password || (group.name!==input && group.password!==input))return;
    const {name,password}=group;
    const href=location.href;
    const host=document.createElement("div");
    host.style.cssText="all:initial!important;position:fixed!important;z-index:2147483647!important;width:26px!important;height:26px!important;overflow:visible!important;margin:0!important;padding:0!important;inset:auto!important;";
    const root=host.attachShadow({mode:"closed"});
    const css=document.createElement("style");
    css.textContent=`
      *{box-sizing:border-box;font:13px/1.4 "Segoe UI","Microsoft JhengHei",sans-serif}
      button{cursor:pointer;background:transparent;border:none;color:inherit;padding:0}
      .key{width:26px;height:26px;display:grid;place-items:center;background:#ad2145;
        border:1px solid #9c1e41;border-radius:7px;color:#fff}
      .key:hover,.key:focus-visible,.key[aria-expanded=true]{background:#971c3e;outline:1px solid #f48098;outline-offset:-1px}
      aside{position:fixed;background:#1b1c22;color:#f3f3f5;border:1px solid #424247;border-radius:12px;
        box-shadow:0 10px 32px #080d1838,0 2px 6px #080d1824;overflow:hidden}
      header,footer{display:flex;align-items:center;gap:8px;padding:10px 13px}
      header{border-bottom:1px solid #343941}
      strong{font-weight:600;color:#ff9bb1}
      small,footer{color:#aaaab4;font-size:12px}
      small,b{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
      header small{flex:1;text-align:right;direction:ltr}
      section{padding:5px;overflow-y:auto;overscroll-behavior:contain;scrollbar-width:thin;scrollbar-color:#495364 transparent}
      .entry{display:flex;align-items:center;gap:10px;width:100%;text-align:left;padding:8px;border-radius:8px}
      .entry:hover,.entry[aria-selected=true],.entry:focus-visible{background:#532839;color:#fff;outline:none}
      i{display:grid;place-items:center;border-radius:8px;background:#412331;color:#ff9bb1;width:32px;height:32px;font-weight:600}
      .entry span{min-width:0;flex:1}
      b{font-size:14px;font-weight:600;unicode-bidi:plaintext}
      em{font-size:14px;color:#efce79;padding-right:6px}
      footer{border-top:1px solid #343941;padding:7px 13px;font-size:11px;justify-content:space-between}
      footer button{color:#ff9bb1;font-size:12px}
      footer button:hover{text-decoration:underline}
      p{margin:8px;line-height:1.55}
    `;
    const el=(tag,text)=>{const n=document.createElement(tag);if(text)n.textContent=text;return n;};
    const key=el("button");
    key.className="key";key.type="button";key.setAttribute("aria-label",t("選擇 Bloodwarden 帳號","Choose a Bloodwarden login"));
    key.setAttribute("aria-haspopup","listbox");
    key.setAttribute("aria-expanded","false");
    key.innerHTML='<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M14 14a6 6 0 1 0-4-4L3 17v4h4v-3h3v-2z"/><circle cx="16.5" cy="7.5" r="1"/></svg>';
    const card=el("aside"), head=el("header"),list=el("section"),foot=el("footer");
    card.hidden=true;
    head.append(el("strong","Bloodwarden"),el("small",location.host));
    const fallback=el("button",t("桌面選擇","Use desktop"));
    fallback.type="button";
    foot.append(el("span",t("↑↓ 選擇   Enter 填入   Esc 關閉","↑↓ Select   Enter Fill   Esc Close")),fallback);
    list.setAttribute("role","listbox");
    list.setAttribute("aria-label",key.getAttribute("aria-label"));
    list.setAttribute("aria-live","polite");
    card.append(head,list,foot);
    root.append(css,key,card);
    if(host.showPopover)host.popover="manual";
    document.documentElement.append(host);
    host.showPopover?.();
    const state=current={input,host};
    let choices=[],shown=[],at=-1,pending=false,epoch=0;
    function valid(){
      if(current!==state || href!==location.href || !host.isConnected ||
        (host.showPopover&&!host.matches(":popover-open")))return false;
      const now=fields(form);
      return now?.password===password && now.name===name;
    }
    function place(){
      if(current!==state)return;
      const r=input.getBoundingClientRect();
      if(!valid() || r.width<81 || r.height<24 || r.bottom<=0 || r.top>=innerHeight){hide();return;}
      host.style.setProperty("left",Math.round(r.right-34)+"px","important");
      host.style.setProperty("top",Math.round(r.top+(r.height-26)/2)+"px","important");
      if(card.hidden)return;
      const width=Math.min(innerWidth-16,Math.max(312,Math.min(428,r.width)));
      const below=innerHeight-r.bottom-14,above=r.top-14;
      const up=below<Math.min(315,85+list.scrollHeight) && above>below;
      card.style.width=width+"px";
      list.style.maxHeight=Math.max(60,Math.min(244,(up?above:below)-78))+"px";
      card.style.left=Math.max(8,Math.min(innerWidth-width-8,r.left))+"px";
      card.style.top=(up?Math.max(6,r.top-card.offsetHeight-6):r.bottom+6)+"px";
    }
    state.place=place;
    function message(text){
      shown=[];at=-1;list.replaceChildren(el("p",text));place();
    }
    function failed(status){
      const messages={
        inactive:t("請切到這個分頁，再點一次帳號欄。","Switch to this tab and click the username field again."),
        pageChanged:t("頁面已變更，請重新載入後再試。","The page changed. Reload it and try again."),
        siteAccess:t("請在 Bloodwarden 擴充功能中啟用此網站的欄位填入。","Enable inline fill for this site in the Bloodwarden extension."),
        locked:t("保險庫已鎖定，請先在 Bloodwarden 解鎖。","Unlock your vault in Bloodwarden first."),
        expired:t("清單已過期，請重新開啟。","List expired. Reopen to refresh."),
        busy:t("保險庫忙碌中，請稍後再試。","Vault busy. Try again shortly.")
      };
      message(messages[status]||t("請開啟 Bloodwarden 並確認瀏覽器連線。","Open Bloodwarden and check the browser connection."));
    }
    function highlight(n){
      at=n;
      for(const [i,row] of [...list.children].entries())row.setAttribute("aria-selected",String(at===i));
      const item=list.children[n];
      if(item.offsetTop<list.scrollTop+list.offsetTop)list.scrollTop=item.offsetTop-list.offsetTop;
      else if(item.offsetTop+item.offsetHeight>list.scrollTop+list.offsetTop+list.clientHeight)
        list.scrollTop=item.offsetTop+item.offsetHeight-list.offsetTop-list.clientHeight;
    }
    function render(filter=""){
      at=-1;list.replaceChildren();
      shown=choices.filter(c=>(c.username+" "+c.title).toLowerCase().includes(filter.trim().toLowerCase()));
      if(!shown.length)return message(t("沒有相符的登入資料","No matching logins"));
      for(const entry of shown){
        const row=el("button"),labels=el("span");
        row.className="entry";row.type="button";row.tabIndex=-1;
        row.setAttribute("role","option");row.setAttribute("aria-selected","false");
        const primary=entry.username||entry.title||t("未命名","Untitled");
        labels.append(el("b",primary),el("small",entry.username?entry.title:location.hostname));
        row.append(el("i",Array.from(primary)[0].toUpperCase()),labels);
        if(entry.favorite)row.append(el("em","★"));
        row.onclick=e=>{if(e.isTrusted && e.target.closest("button")===row)select(entry);};
        list.append(row);
      }
      place();
    }
    function collapse(){
      ++epoch;clearTimeout(state.timer);card.hidden=true;key.setAttribute("aria-expanded","false");
      choices=[];shown=[];at=-1;list.replaceChildren();
    }
    async function open(){
      if(!valid() || pending || !card.hidden)return;
      const seq=++epoch;
      key.setAttribute("aria-expanded","true");
      card.hidden=false;
      message(t("正在尋找帳號…","Finding logins…"));
      state.timer=setTimeout(collapse,30000);
      const answer=await request({kind:"list"});
      if(seq!==epoch || !valid())return;
      if(answer?.status!=="ok")return failed(answer?.status);
      choices=answer.rows;
      foot.firstChild.textContent=answer.more?t("更多帳號請用桌面選擇","More accounts on desktop"):t("↑↓ 選擇   Enter 填入   Esc 關閉","↑↓ Select   Enter Fill   Esc Close");
      render();
    }
    async function select(entry){
      if(pending||!valid()||card.hidden || (entry&&!shown.includes(entry)))return;
      const oldName=name?.value,seq=++epoch;
      pending=true;clearTimeout(state.timer);
      message(entry?t("正在填入…","Filling…"):t("請在桌面選擇帳號","Choose a login in Bloodwarden"));
      const answer=await request(entry?{kind:"pick",token:entry.token}:{kind:"fill"});
      pending=false;
      if(seq!==epoch||!valid()||oldName!==name?.value)return;
      if(!answer?.password){
        failed(answer?.status);
        state.timer=setTimeout(collapse,5000);return;
      }
      apply(answer,seq);
    }
    function apply(answer,seq){
      const set=(el,value)=>{
        edited.delete(el);
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(el,value);
        el.dispatchEvent(new Event("input",{bubbles:true}));
        el.dispatchEvent(new Event("change",{bubbles:true}));
      };
      if(name && answer.username)set(name,answer.username);
      if(valid() && seq===epoch && (!name || !answer.username || name.value===answer.username))set(password,answer.password);
      hide();
    }
    // Only the same visible login form can redeem a selection from the floating
    // palette. Never request a new list or reopen the desktop on window focus.
    state.resume=async()=>{
      if(!choices.length || card.hidden || pending || !valid() || document.activeElement!==input)return;
      const seq=epoch,oldName=name?.value,oldPassword=password.value;
      const answer=await request({kind:"resume",token:choices[0].token});
      if(!answer?.password || seq!==epoch || !valid() || !document.hasFocus() || document.activeElement!==input ||
          oldName!==name?.value || oldPassword!==password.value)return;
      apply(answer,seq);
    };
    root.addEventListener("pointerdown",e=>{if(e.target.closest("button"))e.preventDefault();});
    fallback.onclick=e=>{if(e.isTrusted)select(null);};
    key.onclick=e=>{if(e.isTrusted){if(card.hidden)open();else collapse();}};
    state.open=open;
    state.edit=target=>{
      if(pending || target===password)collapse();
      else if(target===name && !card.hidden && choices.length)render(name.value);
    };
    state.handle=e=>{
      if(e.key==="Escape"){collapse();return;}
      if(e.target!==input)return;
      if(e.key==="Tab"){collapse();return;}
      if(e.altKey && e.key==="ArrowDown"){e.preventDefault();open();return;}
      if(card.hidden||pending||!shown.length)return;
      if(e.key==="ArrowDown"||e.key==="ArrowUp"){
        e.preventDefault();e.stopImmediatePropagation();
        highlight(e.key==="ArrowDown"?(at+1)%shown.length:(at<=0?shown.length-1:at-1));
      }else if(e.key==="Enter" && at>=0){
        e.preventDefault();e.stopImmediatePropagation();select(shown[at]);
      }
    };
    place();
  }
  on(document,"focusin",e=>{
    if(e.target===current?.host)return;
    if(e.target instanceof HTMLInputElement)show(e.target);else hide();
  });
  on(document,"pointerdown",e=>{
    if(e.target!==current?.host && e.target!==current?.input)hide();
  });
  on(document,"click",e=>{
    if(!e.isTrusted || !(e.target instanceof HTMLInputElement))return;
    if(e.target===current?.input || document.activeElement===e.target){
      show(e.target);current?.open();
    }
  });
  on(document,"input",e=>{if(e.isTrusted)current?.edit(e.target);});
  on(document,"keydown",e=>{
    if(!e.isTrusted)return;
    current?.handle(e);
    if(!e.defaultPrevented && e.key==="Enter" && e.target.form)attempted(e.target.form);
  });
  on(window,"focus",e=>{
    if(e.isTrusted && e.target===window)current?.resume();
  });
  on(window,"scroll",()=>current?.place());
  on(window,"resize",()=>current?.place());
  on(window,"pagehide",hide);
  on(document,"visibilitychange",()=>{if(!available())hide();});
  const observer=new MutationObserver(()=>{if(current&&!current.input.isConnected)hide();});
  observer.observe(document.documentElement,{childList:true,subtree:true});
  const stop=message=>{
    if(message?.disable!=="https://"+location.hostname+"/*")return;
    observer.disconnect();lifetime.abort();hide();chrome.runtime.onMessage.removeListener(stop);
    delete globalThis.bloodwardenFields;
  };
  chrome.runtime.onMessage.addListener(stop);
  if(document.activeElement instanceof HTMLInputElement)show(document.activeElement);
})();
