// Gera SuitePrint.ico com o S novo. Uso: node icon.mjs [pasta para PNGs de conferência]
import { deflateSync } from "node:zlib";
import { writeFileSync } from "node:fs";

// Fundo em degradê, do canto claro ao escuro, e a marca em creme
const LIGHT = [0xff, 0x7e, 0x1f];
const DEEP = [0xec, 0x3f, 0x07];
const MARK = [0xff, 0xf4, 0xec];
const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];
// Medidas na grade de 256. Até 24 px a marca é maior e mais grossa, para não fechar.
const LARGE = { reach: 58, up: 26, r: 48, half: 17.5, ball: 37 };
const SMALL = { reach: 62, up: 30, r: 48, half: 20, ball: 38 };

// Distância até um retângulo arredondado centrado em (0,0).
const box = (x, y, half, r) => {
  const qx = Math.abs(x) - half + r;
  const qy = Math.abs(y) - half + r;
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
};
const line = (x, y, ax, ay, bx, by) => {
  const [dx, dy] = [bx - ax, by - ay];
  const t = Math.min(1, Math.max(0, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)));
  return Math.hypot(x - ax - dx * t, y - ay - dy * t);
};
// O gancho de cima do S: braço, curva e ponta. O de baixo é ele mesmo girado 180°.
const hook = (x, y, m) => {
  const left = m === LARGE ? -70 : -76;
  const top = m === LARGE ? -78 : -82;
  const [cx, cy] = [left + m.r, top + m.r];
  const arc = x < cx && y < cy ? Math.abs(Math.hypot(x - cx, y - cy) - m.r) : Infinity;
  return Math.min(line(x, y, m.reach, top, cx, top), line(x, y, left, cy, left, -m.up), arc);
};

function color(x, y, small) {
  if (box(x, y, 0.5, 58 / 256) > 0) return null;
  const m = small ? SMALL : LARGE;
  const [u, v] = [x * 256, y * 256];
  if (Math.hypot(u, v) < m.ball || Math.min(hook(u, v, m), hook(-u, -v, m)) < m.half) return MARK;
  const t = Math.min(1, Math.max(0, ((x + 0.25) * 0.5 + y + 0.5) / 1.25));
  return LIGHT.map((c, i) => c + (DEEP[i] - c) * t);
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
        const c = color(x, y, n <= 24);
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
  if (process.argv[2]) writeFileSync(`${process.argv[2]}/icone-${n}.png`, png(n, px));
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
