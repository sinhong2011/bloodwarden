// Rebuild the offline 2fa.directory snapshot. Review changes before shipping.
const fs = require("node:fs");
const {domainToASCII} = require("node:url");
const source = "https://api.2fa.directory/v3/totp.json";
async function main() {
  const rows = process.argv[2] ? JSON.parse(fs.readFileSync(process.argv[2], "utf8"))
    : await fetch(source, {redirect: "error"}).then(r => r.json());
  const sites = new Map();
  for (const [, entry] of rows) {
    if (!entry.tfa?.includes("totp")) continue;
    const url = URL.parse(entry.documentation) || new URL("https://" + entry.domain);
    if (url.protocol !== "https:" || url.username || url.password || url.port) continue;
    for (const name of [entry.domain, ...entry["additional-domains"] || []]) {
      const host = domainToASCII(name);
      if (/^([a-z0-9-]+\.)+[a-z0-9-]+$/.test(host)) sites.set(host,url.href);
    }
  }
  if (sites.size < 1000) throw Error("Incomplete directory");
  const lines = [...sites.keys()].sort().map(k => k + "\t" + sites.get(k));
  fs.writeFileSync("assets/totp-sites.tsv", lines.join("\n") + "\n");
  console.log(sites.size, "domains");
}
main().catch(e => { console.error(e); process.exitCode = 1; });
