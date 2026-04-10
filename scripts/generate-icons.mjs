#!/usr/bin/env node
// Generates all icon files for Tauri from scratch using raw PNG encoding.
// No dependencies — uses only Node built-ins (zlib, Buffer).
//
// Run: node scripts/generate-icons.mjs
//
// Output files:
//   src-tauri/icons/32x32.png
//   src-tauri/icons/128x128.png
//   src-tauri/icons/128x128@2x.png  (256x256)
//   src-tauri/icons/icon.ico        (contains 256x256 PNG)
//   src-tauri/icons/icon.icns       (contains 128/256/512 PNGs)

import { writeFileSync, mkdirSync } from "node:fs";
import { deflateSync } from "node:zlib";
import { Buffer } from "node:buffer";

// ── CRC32 (needed for PNG chunks) ─────────────────────────────────

const crcTable = new Uint32Array(256);
for (let n = 0; n < 256; n++) {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  crcTable[n] = c >>> 0;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

// ── PNG encoder (RGBA, filter 0) ──────────────────────────────────

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, pixels) {
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // color type: RGBA
  ihdr[10] = 0; // compression
  ihdr[11] = 0; // filter
  ihdr[12] = 0; // interlace

  // Build raw scanlines with filter byte 0 (None) prepended to each row
  const rowStride = 1 + width * 4;
  const raw = Buffer.alloc(height * rowStride);
  for (let y = 0; y < height; y++) {
    raw[y * rowStride] = 0;
    for (let x = 0; x < width; x++) {
      const src = (y * width + x) * 4;
      const dst = y * rowStride + 1 + x * 4;
      raw[dst] = pixels[src];
      raw[dst + 1] = pixels[src + 1];
      raw[dst + 2] = pixels[src + 2];
      raw[dst + 3] = pixels[src + 3];
    }
  }

  const idat = deflateSync(raw);

  return Buffer.concat([
    signature,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", idat),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

// ── Icon rendering ────────────────────────────────────────────────
// Draws an OSOK Sentinel shield: rounded purple square with a
// heraldic shield emblem in the center.

function renderIcon(size) {
  const pixels = new Uint8Array(size * size * 4);
  const cx = size / 2;
  const cy = size / 2;

  // Color palette (matching the app theme)
  const PURPLE_DARK = [74, 56, 189];
  const PURPLE_MID = [108, 92, 231];
  const PURPLE_LIGHT = [148, 132, 255];
  const WHITE = [240, 240, 250];

  const halfSize = size / 2;
  const cornerRadius = size * 0.22;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const idx = (y * size + x) * 4;

      // Rounded square mask
      const dx = Math.max(Math.abs(x - cx) - (halfSize - cornerRadius), 0);
      const dy = Math.max(Math.abs(y - cy) - (halfSize - cornerRadius), 0);
      const cornerDist = Math.sqrt(dx * dx + dy * dy);

      if (cornerDist > cornerRadius) {
        // Outside rounded rect — fully transparent
        pixels[idx] = 0;
        pixels[idx + 1] = 0;
        pixels[idx + 2] = 0;
        pixels[idx + 3] = 0;
        continue;
      }

      // Anti-alias edge of rounded square
      const edgeAlpha = Math.min(1, Math.max(0, cornerRadius - cornerDist + 0.5));

      // Radial gradient: center is PURPLE_LIGHT, edges are PURPLE_DARK
      const cdx = x - cx;
      const cdy = y - cy;
      const dist = Math.sqrt(cdx * cdx + cdy * cdy);
      const t = Math.min(1, dist / halfSize);
      const gradR = Math.round(PURPLE_LIGHT[0] * (1 - t) + PURPLE_DARK[0] * t);
      const gradG = Math.round(PURPLE_LIGHT[1] * (1 - t) + PURPLE_DARK[1] * t);
      const gradB = Math.round(PURPLE_LIGHT[2] * (1 - t) + PURPLE_DARK[2] * t);

      let r = gradR;
      let g = gradG;
      let b = gradB;

      // Heraldic shield in center
      // Normalized coords: -1 to 1 over shield area (60% of icon)
      const sx = (x - cx) / (size * 0.28);
      const sy = (y - cy) / (size * 0.33);

      // Shield shape: rounded top, tapered bottom point
      let inShield = false;
      let onShieldBorder = false;

      if (sx > -1.05 && sx < 1.05 && sy > -1.05 && sy < 1.05) {
        let rightEdge; // x-distance from center to right edge at this sy

        if (sy < -0.7) {
          // Top rounded corners: approximate with quarter circle
          const t2 = (sy + 1.0) / 0.3; // 0 at top, 1 at -0.7
          rightEdge = Math.sin(t2 * Math.PI * 0.5) * 0.95;
        } else if (sy < 0.3) {
          // Straight sides
          rightEdge = 0.95;
        } else {
          // Tapered bottom: linear taper from 0.95 to 0 at sy=1.0
          const t2 = (sy - 0.3) / 0.7;
          rightEdge = 0.95 * (1 - t2 * t2); // ease-out curve
        }

        if (Math.abs(sx) < rightEdge) {
          inShield = true;
          const distFromEdge = (rightEdge - Math.abs(sx)) * size * 0.28;
          if (distFromEdge < size * 0.012) {
            onShieldBorder = true;
          }
          // Also check top and bottom border
          if (sy < -0.92 || sy > 0.93) {
            onShieldBorder = true;
          }
        }
      }

      if (inShield) {
        if (onShieldBorder) {
          // White border
          r = WHITE[0];
          g = WHITE[1];
          b = WHITE[2];
        } else {
          // Shield fill: mid purple, darker than background
          r = Math.round(PURPLE_MID[0] * 0.6);
          g = Math.round(PURPLE_MID[1] * 0.6);
          b = Math.round(PURPLE_MID[2] * 0.6);

          // Draw a checkmark inside the shield
          // Checkmark: two line segments
          // First segment: from (-0.4, 0.1) to (-0.1, 0.4)
          // Second segment: from (-0.1, 0.4) to (0.5, -0.3)
          const thickness = 0.12;

          function distToSeg(px, py, ax, ay, bx, by) {
            const abx = bx - ax;
            const aby = by - ay;
            const apx = px - ax;
            const apy = py - ay;
            const lenSq = abx * abx + aby * aby;
            let tt = (apx * abx + apy * aby) / lenSq;
            tt = Math.max(0, Math.min(1, tt));
            const projx = ax + tt * abx;
            const projy = ay + tt * aby;
            return Math.sqrt((px - projx) ** 2 + (py - projy) ** 2);
          }

          const d1 = distToSeg(sx, sy, -0.4, 0.0, -0.05, 0.4);
          const d2 = distToSeg(sx, sy, -0.05, 0.4, 0.55, -0.3);
          const dCheck = Math.min(d1, d2);

          if (dCheck < thickness) {
            r = WHITE[0];
            g = WHITE[1];
            b = WHITE[2];
          }
        }
      }

      pixels[idx] = r;
      pixels[idx + 1] = g;
      pixels[idx + 2] = b;
      pixels[idx + 3] = Math.round(255 * edgeAlpha);
    }
  }

  return encodePng(size, size, pixels);
}

// ── ICO format (Windows) ──────────────────────────────────────────
// Container with 6-byte header, 16-byte directory entry, PNG data.
// Windows Vista+ supports PNG inside ICO, which gives us alpha support.

function buildIco(pngBuffer, size) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // type = ICO
  header.writeUInt16LE(1, 4); // 1 image

  const dir = Buffer.alloc(16);
  dir[0] = size >= 256 ? 0 : size; // width (0 = 256)
  dir[1] = size >= 256 ? 0 : size; // height
  dir[2] = 0; // color count
  dir[3] = 0; // reserved
  dir.writeUInt16LE(1, 4); // color planes
  dir.writeUInt16LE(32, 6); // bits per pixel
  dir.writeUInt32LE(pngBuffer.length, 8); // image size
  dir.writeUInt32LE(22, 12); // offset (6 header + 16 dir entry)

  return Buffer.concat([header, dir, pngBuffer]);
}

// ── ICNS format (macOS) ───────────────────────────────────────────
// "icns" magic + total length + a series of (4-char type + length + PNG) entries.
// Entry length includes its own 8-byte header.

function icnsEntry(type, data) {
  const header = Buffer.alloc(8);
  header.write(type, 0, 4, "ascii");
  header.writeUInt32BE(data.length + 8, 4);
  return Buffer.concat([header, data]);
}

function buildIcns(entries) {
  const body = Buffer.concat(entries);
  const header = Buffer.alloc(8);
  header.write("icns", 0, 4, "ascii");
  header.writeUInt32BE(body.length + 8, 4);
  return Buffer.concat([header, body]);
}

// ── Generate all files ────────────────────────────────────────────

const iconsDir = "src-tauri/icons";
mkdirSync(iconsDir, { recursive: true });

console.log("Rendering 32x32...");
const png32 = renderIcon(32);
writeFileSync(`${iconsDir}/32x32.png`, png32);

console.log("Rendering 128x128...");
const png128 = renderIcon(128);
writeFileSync(`${iconsDir}/128x128.png`, png128);

console.log("Rendering 256x256 (@2x)...");
const png256 = renderIcon(256);
writeFileSync(`${iconsDir}/128x128@2x.png`, png256);

console.log("Rendering 512x512 (for ICNS)...");
const png512 = renderIcon(512);

console.log("Building icon.ico...");
writeFileSync(`${iconsDir}/icon.ico`, buildIco(png256, 256));

console.log("Building icon.icns...");
const icns = buildIcns([
  icnsEntry("ic07", png128), // 128x128 PNG
  icnsEntry("ic08", png256), // 256x256 PNG
  icnsEntry("ic09", png512), // 512x512 PNG
]);
writeFileSync(`${iconsDir}/icon.icns`, icns);

console.log("\nDone. Files written to", iconsDir);
