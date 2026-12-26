// Rasterize the SVG at each target size, including native small icons for Explorer.
const fs = require("node:fs");
const { chromium } = require(process.env.CWARDEN_PLAYWRIGHT || "playwright");
(async () => {
  const browser = await chromium.launch({channel:"msedge",headless:true});
  try {
    const page = await browser.newPage();
    const sizes = [16,20,24,32,40,48,64,128,256];
    const dir = Buffer.alloc(6 + 16 * sizes.length);
    dir.writeUInt16LE(1,2);
    dir.writeUInt16LE(sizes.length,4);
    let offset = dir.length;
    const images = [];
    for (const [index,size] of sizes.entries()) {
      const svg = fs.readFileSync("assets/mark.svg","utf8");
      const bytes = await page.evaluate(async ({svg,size}) => {
        const img = new Image();
        img.src = "data:image/svg+xml,"+encodeURIComponent(svg);
        await img.decode();
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = size;
        canvas.getContext("2d").drawImage(img,0,0,size,size);
        return canvas.toDataURL().split(",")[1];
      }, {svg,size});
      const png = Buffer.from(bytes, "base64");
      if (size === 256) fs.writeFileSync("assets/cwarden.png",png);
      if ([16,32,48,128].includes(size)) fs.writeFileSync("extension/icon"+size+".png",png);
      const pos = 6 + 16 * index;
      dir[pos] = dir[pos+1] = size % 256;
      dir.writeUInt16LE(1,pos+4);
      dir.writeUInt16LE(32,pos+6);
      dir.writeUInt32LE(png.length,pos+8);
      dir.writeUInt32LE(offset,pos+12);
      offset += png.length;
      images.push(png);
    }
    fs.writeFileSync("assets/cwarden.ico",Buffer.concat([dir,...images]));
  } finally {
    await browser.close();
  }
})();
