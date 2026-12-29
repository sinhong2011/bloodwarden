// Regenerate the checked-in Windows and extension icons from the original SVG.
// Requires @resvg/resvg-js 2.6.2 for this script only.
const { readFileSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");
const { Resvg } = require("@resvg/resvg-js");
const root = join(__dirname, "..");
const svg = readFileSync(join(root, "assets/bloodwarden.svg"));
const sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
const directory = Buffer.alloc(6 + 16 * sizes.length);
directory.writeUInt16LE(1, 2); // ICO
directory.writeUInt16LE(sizes.length, 4);
const chunks = [directory];
let offset = directory.length;
for (const [index, size] of sizes.entries()) {
  const png = new Resvg(svg, {
    font: { loadSystemFonts: false },
    fitTo: { mode: "width", value: size }
  }).render().asPng();
  if (size === 256) writeFileSync(join(root, "assets/bloodwarden.png"), png);
  if ([16, 32, 48, 128].includes(size)) writeFileSync(join(root, `extension/icon${size}.png`), png);
  const entry = 6 + index * 16;
  directory[entry] = directory[entry + 1] = size % 256;
  directory.writeUInt16LE(1, entry + 4);
  directory.writeUInt16LE(32, entry + 6);
  directory.writeUInt32LE(png.length, entry + 8);
  directory.writeUInt32LE(offset, entry + 12);
  chunks.push(png);
  offset += png.length;
}
writeFileSync(join(root, "desktop/bloodwarden.ico"), Buffer.concat(chunks));
