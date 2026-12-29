// Isolated Edge test of the real extension, native host, Windows Hello and vault.
// Requires user interaction. Never targets the user's default browser profile.
const {chromium}=require(process.env.BLOODWARDEN_PLAYWRIGHT || "playwright");
const assert=require("node:assert/strict");
const crypto=require("node:crypto");
const fs=require("node:fs"),os=require("node:os"),path=require("node:path");
const origin="https://login.example.org";
const ext=fs.mkdtempSync(path.join(os.tmpdir(),"bloodwarden-edge-"));
const bytes=s=>Buffer.from(s,"base64url");
const challenges=[crypto.randomBytes(32),crypto.randomBytes(32)];
const username="hello-"+crypto.randomUUID().slice(0,6)+"@example.org";
const handle=crypto.randomBytes(16);
(async()=>{
  // Only the synthetic origin gets a preset grant in the headless test profile.
  fs.cpSync(path.resolve("extension"),ext,{recursive:true});
  if (process.env.BLOODWARDEN_TRIAL==="1") {
    const worker=path.join(ext,"worker.js");
    fs.writeFileSync(worker,fs.readFileSync(worker,"utf8").replaceAll("com.cwarden.bridge","com.cwarden.trial"));
  }
  const file=path.join(ext,"manifest.json");
  fs.writeFileSync(file,JSON.stringify({...JSON.parse(fs.readFileSync(file)),host_permissions:[origin+"/*"]}));
  const context=await chromium.launchPersistentContext("",{channel:"msedge",headless:true,
    args:["--disable-extensions-except="+ext,"--load-extension="+ext]});
  try{
    const sw=context.serviceWorkers()[0]??await context.waitForEvent("serviceworker",{timeout:9000});
    assert.equal(sw.url(),"chrome-extension://cfpfkfdmecmlkcefnlmkfcpjdafnlcki/worker.js");
    await context.route("**/*",r=>r.fulfill({contentType:"text/html",body:"<title>Bloodwarden local test</title>"}));
    const page=await context.newPage();
    await page.goto(origin+"/");
    const start=async(create,id)=>{
      const challenge=challenges[create?0:1];
      const worker=sw.evaluate(async url=>{
        const tab=(await chrome.tabs.query({active:true})).find(t=>t.url===url);
        if(!tab)throw Error("test tab missing");
        return passkey(tab);
      },page.url()).then(()=>null,e=>e);
      await page.waitForFunction(()=>navigator.credentials[Symbol.for("Bloodwarden.pending")],null,{timeout:5000});
      console.log(create?"Waiting for desktop registration + Windows Hello":"Waiting for desktop assertion + Windows Hello");
      const res=await page.evaluate(async({create,id,username,handle,challenge})=>{
        const options={challenge:new Uint8Array(challenge),timeout:90000,userVerification:"required"};
        if(create)Object.assign(options,{rp:{name:"Bloodwarden test",id:"example.org"},
          user:{name:username,displayName:"Hello Test",id:new Uint8Array(handle)},pubKeyCredParams:[{alg:-7,type:"public-key"}],
          authenticatorSelection:{userVerification:"required",residentKey:"required"}});
        else Object.assign(options,{rpId:"example.org",allowCredentials:[{type:"public-key",id:new Uint8Array(id)}]});
        return (await navigator.credentials[create?"create":"get"]({publicKey:options})).toJSON();
      },{create,id,username,handle:[...handle],challenge:[...challenge]}).catch(async e=>{throw await worker??e});
      if(await worker)throw await worker;
      const client=JSON.parse(bytes(res.response.clientDataJSON));
      assert.equal(client.origin,origin);
      assert.equal(client.type,create?"webauthn.create":"webauthn.get");
      assert.equal(client.challenge,challenge.toString("base64url"));
      const auth=bytes(res.response.authenticatorData);
      assert.deepEqual(auth.subarray(0,32),crypto.createHash("sha256").update("example.org").digest());
      assert.equal(auth[32]&5,5);
      return res;
    };
    const created=await start(true,null);
    console.log("Registration received, UP and UV verified");
    const key=crypto.createPublicKey({key:bytes(created.response.publicKey),type:"spki",format:"der"});
    const signed=await start(false,[...bytes(created.id)]);
    assert.equal(created.id,signed.id);
    const result=signed.response;
    assert.deepEqual(bytes(result.userHandle),handle);
    const data=Buffer.concat([bytes(result.authenticatorData),crypto.createHash("sha256").update(bytes(result.clientDataJSON)).digest()]);
    assert(crypto.verify("sha256",data,key,bytes(result.signature)));
    console.log("PASS: Edge -> desktop -> Windows Hello registration and assertion, signature verified");
  }finally{await context.close();}
})().catch(e=>{console.error(e.message);process.exitCode=1}).finally(()=>fs.rmSync(ext,{recursive:true,force:true}));
