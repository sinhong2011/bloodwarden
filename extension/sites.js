const zh=chrome.i18n.getUILanguage().toLowerCase().startsWith("zh");
const t=(en,tw)=>zh?tw:en;
const el=selector=>document.querySelector(selector);
const hosts=el("#hosts"), enable=el("#enable"), note=el("#status");
document.documentElement.lang=zh?"zh-Hant":"en";
el("h1").textContent=t("Inline autofill","欄位自動填入");
document.title=el("h1").textContent+" · Bloodwarden";
el("#intro").textContent=t(
  "Click a username or password field to choose a login. Bloodwarden can read and change HTTPS pages on the sites you allow and offer to save logins. It never submits the form.",
  "點帳號或密碼欄即可選擇登入資料。Bloodwarden 可讀取及變更已允許網站的 HTTPS 頁面，並提示儲存登入資料。表單由你自行送出。");
el("label").textContent=t("Hostnames, one per line","每行輸入一個主機名稱");
el("h2").textContent=t("Enabled in this browser profile","此瀏覽器設定檔已啟用的網站");
enable.textContent=t("Allow sites","允許網站");
const failure=t("Could not update sites. Check browser permissions.","無法更新，請檢查瀏覽器網站權限。");
async function refresh(){
  const list=await chrome.runtime.sendMessage({kind:"sites"});
  if(!Array.isArray(list))throw Error();
  const ul=el("ul");
  ul.replaceChildren();
  for(const host of list.sort()){
    const li=document.createElement("li"), remove=document.createElement("button");
    remove.textContent=t("Disable","停用");
    remove.setAttribute("aria-label",remove.textContent+" "+host);
    remove.onclick=async()=>{
      try{
        if(!await chrome.permissions.remove({origins:["https://"+host+"/*"]}))throw Error();
        if((await refresh()).includes(host))throw Error();
        note.textContent=t("Disabled for ","已停用 ")+host;
      }catch{note.textContent=failure;}
    };
    li.append(host,remove);ul.append(li);
  }
  if(!list.length){
    const li=document.createElement("li");
    li.textContent=t("No sites enabled","尚未啟用任何網站");ul.append(li);
  }
  return list;
}
el("form").onsubmit=async event=>{
  event.preventDefault();
  const names=[...new Set(hosts.value.trim().split(/\s+/))];
  if(names.some(name=>{
    try{return !name || /[*/?#@%\\:]/.test(name) || new URL("https://"+name).hostname!==name.toLowerCase();}
    catch{return true;}
  })){
    note.textContent=t("Use exact hostnames only, without paths or wildcards.","請只填主機名稱，不含路徑或萬用字元。");return;
  }
  enable.disabled=true;
  try{
    const origins=names.map(name=>"https://"+name.toLowerCase()+"/*");
    if(!await chrome.permissions.request({origins})){
      note.textContent=t("Permission declined. No sites added.","未授權，沒有新增網站。");return;
    }
    const enabled=await refresh();
    if(names.some(n=>!enabled.includes(n.toLowerCase())))throw Error();
    hosts.value="";
    note.textContent=t("Enabled. Click the username field to choose a login.","已啟用，點帳號欄即可選擇登入資料。");
  }catch{note.textContent=failure;}
  finally{enable.disabled=false;}
};
(async()=>{
  const enabled=await refresh();
  const suggested=await (await fetch("suggested-sites.json")).json();
  hosts.value=suggested.filter(h=>!enabled.includes(h)).join("\n");
})().catch(()=>{note.textContent=failure;}).finally(()=>{enable.disabled=false;});
