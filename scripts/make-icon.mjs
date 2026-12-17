// Generates a 1024x1024 source icon (red disc + white play triangle) using only Node built-ins.
import { deflateSync, crc32 } from "node:zlib";
import { writeFileSync } from "node:fs";

const N = 1024;
const buf = Buffer.alloc(N * N * 4);
const c = N / 2;
const R = N * 0.46;
function cov(x, y) { // supersampled coverage of the disc and the triangle
  let disc = 0, tri = 0;
  for (let sy = 0; sy < 3; sy++) for (let sx = 0; sx < 3; sx++) {
    const px = x + (sx + 0.5) / 3, py = y + (sy + 0.5) / 3;
    if ((px - c) ** 2 + (py - c) ** 2 <= R * R) disc++;
    const a = [c - N * 0.12, c - N * 0.19], b = [c - N * 0.12, c + N * 0.19], d = [c + N * 0.2, c];
    const s = (p, q, r) => (p[0] - r[0]) * (q[1] - r[1]) - (q[0] - r[0]) * (p[1] - r[1]);
    const p = [px, py];
    const d1 = s(p, a, b), d2 = s(p, b, d), d3 = s(p, d, a);
    const neg = d1 < 0 || d2 < 0 || d3 < 0, pos = d1 > 0 || d2 > 0 || d3 > 0;
    if (!(neg && pos)) tri++;
  }
  return [disc / 9, tri / 9];
}
for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
  const [d, t] = cov(x, y);
  const i = (y * N + x) * 4;
  const r = 244 * (1 - t) + 255 * t, g = 67 * (1 - t) + 255 * t, b = 54 * (1 - t) + 255 * t;
  buf[i] = r; buf[i + 1] = g; buf[i + 2] = b; buf[i + 3] = Math.round(d * 255);
}
const raw = Buffer.alloc((N * 4 + 1) * N);
for (let y = 0; y < N; y++) { raw[y * (N * 4 + 1)] = 0; buf.copy(raw, y * (N * 4 + 1) + 1, y * N * 4, (y + 1) * N * 4); }
const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(td) >>> 0); return Buffer.concat([l, td, crc]); };
const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(N, 0); ihdr.writeUInt32BE(N, 4); ihdr[8] = 8; ihdr[9] = 6;
writeFileSync(process.argv[2] ?? "app-icon.png", Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]));
