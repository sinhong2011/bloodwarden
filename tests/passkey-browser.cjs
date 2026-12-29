// Run with Playwright Chromium and the synthetic public fixture from webauthn_roundtrip.
const {chromium} = require(process.env.BLOODWARDEN_PLAYWRIGHT || "playwright");
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const crypto = require("node:crypto");
const [registration, assertion] = JSON.parse(fs.readFileSync(".build/passkey-fixture.json"));
const bytes = s=>Buffer.from(s,"base64url");
(async()=>{
  const ext = path.resolve("extension");
  const context = await chromium.launchPersistentContext("", {channel:"chromium",headless:true,
    args:["--disable-extensions-except="+ext,"--load-extension="+ext]});
  try {
    const sw = context.serviceWorkers()[0] ?? await context.waitForEvent("serviceworker",{timeout:8000});
    const page = await context.newPage();
    await context.route("**/*",r=>r.fulfill({contentType:"text/html",body:"<title>Test</title>"}));
    await page.goto("https://login.example.org/");
    const source = await sw.evaluate(()=>armPasskey.toString());
    const [created,signed,aborted] = await page.evaluate(async ([arm,registration,assertion])=>{
      const api = navigator.credentials;
      const get = api.get, create = api.create;
      async function call(method,reply) {
        const id = new Uint8Array(16).fill(17);
        const publicKey = {challenge:new Uint8Array(32).fill(35), rp:{id:"example.org",name:"Test"},
          rpId:"example.org", user:{id,name:"test@example.org",displayName:"Test"},
          pubKeyCredParams:[{type:"public-key",alg:-7}], extensions:{credProps:true}};
        const controller = new AbortController();
        const name = crypto.randomUUID();
        const request = eval("("+arm+")")(location.href,name);
        const promise = api[method]({publicKey,signal:controller.signal});
        const op = await request;
        if (get !== api.get || create !== api.create) throw Error("not restored");
        if (!reply) {
          controller.abort();
          return promise.then(()=>false,e=>e.name==="AbortError");
        }
        window.dispatchEvent(new CustomEvent(name,{detail:reply}));
        const result = await promise;
        if (!(result instanceof PublicKeyCredential) || !(result.rawId instanceof ArrayBuffer) ||
            !(result.response instanceof AuthenticatorResponse)) throw Error("type");
        if (method === "create" && !result.getClientExtensionResults().credProps.rk) throw Error("properties");
        return {op,credential:result.toJSON()};
      }
      return [await call("create",registration),await call("get",assertion),await call("get",null)];
    },[source,registration,assertion]);
    assert.equal(aborted,true);
    assert.equal(created.op.create,true);
    assert.equal(signed.op.create,false);
    assert.equal(created.op.handle,assertion.userHandle);
    assert.equal(created.credential.id,signed.credential.id);
    assert.equal(created.credential.response.publicKeyAlgorithm,-7);
    for (const {op,credential} of [created,signed]) {
      assert.equal(op.rp,"example.org");
      const client=JSON.parse(bytes(credential.response.clientDataJSON));
      assert.equal(client.origin,"https://login.example.org");
      assert.equal(client.challenge,op.challenge);
    }
    const key = crypto.createPublicKey({key:bytes(created.credential.response.publicKey),type:"spki",format:"der"});
    const result=signed.credential.response;
    const message=Buffer.concat([bytes(result.authenticatorData),
      crypto.createHash("sha256").update(bytes(result.clientDataJSON)).digest()]);
    assert(crypto.verify("sha256",message,key,bytes(result.signature)));
    console.log("Chromium WebAuthn registration, assertion, signature and abort OK");
  } finally {await context.close();}
})().catch(error=>{console.error(error);process.exitCode=1});
