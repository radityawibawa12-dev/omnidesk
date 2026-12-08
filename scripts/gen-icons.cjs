// Generates the OmniDesk icon set without any image dependencies.
// Mark: a citrus ring with a gap (launcher) on a graphite rounded tile.
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const OUT = path.join(__dirname, "..", "src-tauri", "icons");
fs.mkdirSync(OUT, { recursive: true });

const S = 512;
const SS = 3; // supersampling factor
const W = S * SS;

function mix(a, b, t) {
  return [
    Math.round(a[0] + (b[0] - a[0]) * t),
    Math.round(a[1] + (b[1] - a[1]) * t),
    Math.round(a[2] + (b[2] - a[2]) * t),
  ];
}

function insideRoundedRect(x, y, w, h, r) {
  const cx = Math.min(Math.max(x, r), w - r);
  const cy = Math.min(Math.max(y, r), h - r);
  const dx = x - cx;
  const dy = y - cy;
  return dx * dx + dy * dy <= r * r;
}

function colorAt(px, py) {
  // coordinates in 512-space
  const x = px / SS;
  const y = py / SS;

  const pad = 12;
  const radius = 112;
  if (!insideRoundedRect(x, y, S, S, radius)) return null;

  // Vertical graphite gradient
  const t = y / S;
  let rgb = mix([20, 22, 27], [8, 9, 11], t);

  // Subtle inner border
  const edge = Math.min(x, y, S - x, S - y);
  if (edge < 16) {
    rgb = mix(rgb, [58, 62, 72], Math.max(0, (16 - edge) / 16) * 0.55);
  } else if (edge < pad + 3) {
    rgb = mix(rgb, [40, 44, 52], 0.5);
  }

  const cx = S / 2;
  const cy = S / 2;
  const dx = x - cx;
  const dy = y - cy;
  const dist = Math.sqrt(dx * dx + dy * dy);

  // Citrus ring with a 46-degree gap at the top-right
  const ringR = 150;
  const ringW = 46;
  let angle = Math.atan2(dy, dx); // -PI..PI
  let deg = (angle * 180) / Math.PI;
  if (deg < 0) deg += 360;
  const gapStart = 18;
  const gapEnd = 64;
  const inGap = deg >= gapStart && deg <= gapEnd;

  if (Math.abs(dist - ringR) <= ringW / 2 && !inGap) {
    const shade = mix([230, 251, 142], [198, 232, 79], (y - (cy - ringR)) / (ringR * 2));
    rgb = shade;
    // soft outer glow
  } else if (dist > ringR - ringW / 2 - 10 && dist < ringR + ringW / 2 + 10 && !inGap) {
    const falloff = 1 - Math.min(1, Math.abs(dist - ringR) / (ringW / 2 + 10));
    rgb = mix(rgb, [216, 243, 107], Math.max(0, falloff) * 0.16);
  }

  // Center dot
  if (dist <= 30) {
    rgb = mix([230, 251, 142], [216, 243, 107], 0.5);
  }

  // Gap terminal dots (like a trackpad gesture)
  const dotR = 18;
  for (const d of [gapStart, gapEnd]) {
    const rad = (d * Math.PI) / 180;
    const ox = cx + Math.cos(rad) * ringR;
    const oy = cy + Math.sin(rad) * ringR;
    const dd = Math.hypot(x - ox, y - oy);
    if (dd <= dotR) rgb = [12, 13, 16];
  }

  return rgb;
}

// Render supersampled
const big = Buffer.alloc(W * W * 4);
for (let y = 0; y < W; y++) {
  for (let x = 0; x < W; x++) {
    const rgb = colorAt(x, y);
    const i = (y * W + x) * 4;
    if (!rgb) {
      big[i] = 0;
      big[i + 1] = 0;
      big[i + 2] = 0;
      big[i + 3] = 0;
    } else {
      big[i] = rgb[0];
      big[i + 1] = rgb[1];
      big[i + 2] = rgb[2];
      big[i + 3] = 255;
    }
  }
}

function downscale(size) {
  const out = Buffer.alloc(size * size * 4);
  const factor = W / size;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let r = 0, g = 0, b = 0, a = 0, n = 0;
      const x0 = Math.floor(x * factor);
      const y0 = Math.floor(y * factor);
      const x1 = Math.min(W, Math.ceil((x + 1) * factor));
      const y1 = Math.min(W, Math.ceil((y + 1) * factor));
      for (let sy = y0; sy < y1; sy++) {
        for (let sx = x0; sx < x1; sx++) {
          const i = (sy * W + sx) * 4;
          const alpha = big[i + 3] / 255;
          r += big[i] * alpha;
          g += big[i + 1] * alpha;
          b += big[i + 2] * alpha;
          a += big[i + 3];
          n++;
        }
      }
      const o = (y * size + x) * 4;
      const alphaAvg = a / n;
      if (alphaAvg <= 0) {
        out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      } else {
        const wsum = (a / 255) || 1;
        out[o] = Math.round(r / wsum);
        out[o + 1] = Math.round(g / wsum);
        out[o + 2] = Math.round(b / wsum);
        out[o + 3] = Math.round(alphaAvg);
      }
    }
  }
  return out;
}

// ---- PNG encoder ----
const crcTable = (() => {
  const table = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crc]);
}

function encodePng(rgba, size) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", idat),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function writePng(name, size) {
  const png = encodePng(downscale(size), size);
  fs.writeFileSync(path.join(OUT, name), png);
  return png;
}

const png32 = writePng("32x32.png", 32);
writePng("128x128.png", 128);
const png256 = writePng("128x128@2x.png", 256);
writePng("icon.png", 512);
writePng("Square44x44Logo.png", 44);
writePng("Square150x150Logo.png", 150);
writePng("StoreLogo.png", 50);

// Windows ICO containing a PNG-compressed 256px image (Vista+).
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2); // icon type
header.writeUInt16LE(1, 4); // count

const entry = Buffer.alloc(16);
entry[0] = 0; // 256
entry[1] = 0; // 256
entry[2] = 0;
entry[3] = 0;
entry.writeUInt16LE(1, 4); // planes
entry.writeUInt16LE(32, 6); // bpp
entry.writeUInt32LE(png256.length, 8);
entry.writeUInt32LE(22, 12);

fs.writeFileSync(path.join(OUT, "icon.ico"), Buffer.concat([header, entry, png256]));

console.log("icons written:", fs.readdirSync(OUT).join(", "));
