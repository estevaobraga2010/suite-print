// Gera assets/SuitePrint.ico. Uso: node tools/icon.mjs [pasta para PNGs de conferência]
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

const TILE = [0, 0, 0];
const EDGE = [0x34, 0x34, 0x3c];
const FRAME = [255, 255, 255];
const LENS = [0x2b, 0x65, 0xff]; // mesmo azul de ACCENT em src/ui.rs
const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];

// Distância até um retângulo arredondado centrado em (0,0).
const box = (x, y, half, r) => {
  const qx = Math.abs(x) - half + r;
  const qy = Math.abs(y) - half + r;
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
};

function color(x, y, small) {
  const tile = box(x, y, 0.5, 0.225);
  if (tile > 0) return null;
  const half = 0.292;
  const stroke = small ? 0.058 : 0.046; // metade da espessura
  const gap = small ? 0.135 : 0.125;
  if (Math.hypot(x, y) < (small ? 0.142 : 0.132)) return LENS;
  const [ax, ay] = [Math.abs(x), Math.abs(y)];
  const arm = ax > gap && ay > gap && Math.abs(box(x, y, half, 0.1)) < stroke;
  const cap = Math.min(Math.hypot(ax - gap, ay - half), Math.hypot(ax - half, ay - gap)) < stroke;
  if (arm || cap) return FRAME;
  return !small && tile > -0.014 ? EDGE : TILE;
}

function render(n) {
  const out = Buffer.alloc(n * n * 4);
  const k = 8;
  for (let py = 0; py < n; py++)
    for (let px = 0; px < n; px++) {
      const sum = [0, 0, 0];
      let hit = 0;
      for (let i = 0; i < k * k; i++) {
        const x = (px + ((i % k) + 0.5) / k) / n - 0.5;
        const y = (py + (Math.floor(i / k) + 0.5) / k) / n - 0.5;
        const c = color(x, y, n <= 32);
        if (!c) continue;
        hit++;
        for (let j = 0; j < 3; j++) sum[j] += c[j];
      }
      const o = (py * n + px) * 4;
      if (hit) for (let j = 0; j < 3; j++) out[o + j] = Math.round(sum[j] / hit);
      out[o + 3] = Math.round((hit * 255) / (k * k));
    }
  return out;
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n >>> 0;
});
const crc = (b) => {
  let c = 0xffffffff;
  for (const v of b) c = crcTable[(c ^ v) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};
function png(n, rgba) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const b = Buffer.alloc(body.length + 8);
    b.writeUInt32BE(data.length, 0);
    body.copy(b, 4);
    b.writeUInt32BE(crc(body), body.length + 4);
    return b;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(n, 0);
  head.writeUInt32BE(n, 4);
  head.set([8, 6, 0, 0, 0], 8);
  const raw = Buffer.alloc(n * (n * 4 + 1));
  for (let y = 0; y < n; y++) rgba.copy(raw, y * (n * 4 + 1) + 1, y * n * 4, (y + 1) * n * 4);
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  return Buffer.concat([sig, chunk("IHDR", head), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
function dib(n, rgba) {
  const mask = Math.ceil(n / 32) * 4 * n;
  const b = Buffer.alloc(40 + n * n * 4 + mask);
  b.writeUInt32LE(40, 0);
  b.writeInt32LE(n, 4);
  b.writeInt32LE(n * 2, 8);
  b.writeUInt16LE(1, 12);
  b.writeUInt16LE(32, 14);
  b.writeUInt32LE(n * n * 4 + mask, 20);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const s = (y * n + x) * 4;
      b.set([rgba[s + 2], rgba[s + 1], rgba[s], rgba[s + 3]], 40 + ((n - 1 - y) * n + x) * 4);
    }
  return b;
}

const images = SIZES.map((n) => {
  const px = render(n);
  if (process.argv[2]) writeFileSync(`${process.argv[2]}/icon-${n}.png`, png(n, px));
  return n === 256 ? png(n, px) : dib(n, px);
});
const head = Buffer.alloc(6 + 16 * SIZES.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(SIZES.length, 4);
let at = head.length;
images.forEach((im, i) => {
  const e = 6 + i * 16;
  head[e] = head[e + 1] = SIZES[i] % 256;
  head.writeUInt16LE(1, e + 4);
  head.writeUInt16LE(32, e + 6);
  head.writeUInt32LE(im.length, e + 8);
  head.writeUInt32LE(at, e + 12);
  at += im.length;
});
writeFileSync(new URL("../assets/SuitePrint.ico", import.meta.url), Buffer.concat([head, ...images]));
