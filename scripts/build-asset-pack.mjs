// Packs catalog icons into a zip the app downloads after install, and pins it for the app.
// Usage: node scripts/build-asset-pack.mjs [--dataset DIR] [--out DIR] [--version N]
//                                          [--categories fish,insect,...] [--url URL]
//   --dataset     defaults to data-raw/petit_planet_vi_dataset_ver1
//   --out         defaults to dist-assets (not in Git; upload the zip to the asset host)
//   --version     pack version, defaults to 1 (bump it when the images change)
//   --categories  catalog categories whose icons go in, defaults to fish (what the app shows today)
//   --url         where the app downloads the zip; kept from the current pin when left out
//
// Writes dist-assets/images-v<N>.zip, dist-assets/assets-manifest.json and
// src-tauri/resources/assets-pack.json (committed, bundled: version, file, size, SHA-256, URL).
// The zip is store-only (WebP is already compressed) with fixed timestamps, so the
// same images always produce the same bytes and the same SHA-256.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { crc32 } from "node:zlib";

const arg = (name, fallback) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
};
const datasetDir = arg("dataset", "data-raw/petit_planet_vi_dataset_ver1");
const outDir = arg("out", "dist-assets");
const packVersion = Number(arg("version", 1));
const categories = new Set(arg("categories", "fish").split(","));
const pinPath = "src-tauri/resources/assets-pack.json";
const oldPin = existsSync(pinPath) ? JSON.parse(readFileSync(pinPath, "utf8")) : {};
const url = arg("url", oldPin.url ?? "");

const catalog = JSON.parse(readFileSync("src-tauri/resources/catalog.json", "utf8"));
const files = [...new Set(catalog.items.filter((i) => categories.has(i.category) && i.icon).map((i) => i.icon))]
  .filter((name) => /^images\/[a-z0-9_-]+\/[A-Za-z0-9_-]+\.webp$/.test(name))
  .map((name) => ({ abs: join(datasetDir, name), name }))
  .filter((f) => existsSync(f.abs) || (console.warn(`missing ${f.abs}`), false))
  .sort((a, b) => (a.name < b.name ? -1 : 1));

// 1980-01-01 00:00 in DOS format: the fixed timestamp for every entry.
const DOS_TIME = 0;
const DOS_DATE = (0 << 9) | (1 << 5) | 1;

const chunks = [];
const central = [];
const manifestFiles = {};
let offset = 0;

for (const f of files) {
  const data = readFileSync(f.abs);
  const name = Buffer.from(f.name, "utf8");
  const crc = crc32(data);
  manifestFiles[f.name] = { size: data.length, sha256: createHash("sha256").update(data).digest("hex") };

  const local = Buffer.alloc(30);
  local.writeUInt32LE(0x04034b50, 0);
  local.writeUInt16LE(20, 4); // version needed
  local.writeUInt16LE(0x0800, 6); // flags: UTF-8 names
  local.writeUInt16LE(0, 8); // method: store
  local.writeUInt16LE(DOS_TIME, 10);
  local.writeUInt16LE(DOS_DATE, 12);
  local.writeUInt32LE(crc, 14);
  local.writeUInt32LE(data.length, 18);
  local.writeUInt32LE(data.length, 22);
  local.writeUInt16LE(name.length, 26);
  local.writeUInt16LE(0, 28);
  chunks.push(local, name, data);

  const cd = Buffer.alloc(46);
  cd.writeUInt32LE(0x02014b50, 0);
  cd.writeUInt16LE(20, 4); // version made by
  cd.writeUInt16LE(20, 6);
  cd.writeUInt16LE(0x0800, 8);
  cd.writeUInt16LE(0, 10);
  cd.writeUInt16LE(DOS_TIME, 12);
  cd.writeUInt16LE(DOS_DATE, 14);
  cd.writeUInt32LE(crc, 16);
  cd.writeUInt32LE(data.length, 20);
  cd.writeUInt32LE(data.length, 24);
  cd.writeUInt16LE(name.length, 28);
  cd.writeUInt32LE(offset, 42);
  central.push(cd, name);

  offset += local.length + name.length + data.length;
}

const cdSize = central.reduce((n, b) => n + b.length, 0);
const end = Buffer.alloc(22);
end.writeUInt32LE(0x06054b50, 0);
end.writeUInt16LE(files.length, 8);
end.writeUInt16LE(files.length, 10);
end.writeUInt32LE(cdSize, 12);
end.writeUInt32LE(offset, 16);

if (files.length > 0xffff || offset + cdSize > 0xffffffff) {
  console.error("Pack exceeds plain zip limits (65535 entries / 4 GiB); add zip64 support.");
  process.exit(1);
}

const zip = Buffer.concat([...chunks, ...central, end]);
const zipName = `images-v${packVersion}.zip`;
const manifest = {
  pack_version: packVersion,
  file: zipName,
  size: zip.length,
  sha256: createHash("sha256").update(zip).digest("hex"),
  count: files.length,
  files: manifestFiles,
};

mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, zipName), zip);
writeFileSync(join(outDir, "assets-manifest.json"), JSON.stringify(manifest) + "\n");
const pin = { pack_version: packVersion, file: zipName, size: zip.length, sha256: manifest.sha256, count: files.length, url };
writeFileSync(pinPath, JSON.stringify(pin, null, 2) + "\n");
console.log(`Wrote ${join(outDir, zipName)}: ${files.length} files, ${(zip.length / 1048576).toFixed(2)} MiB`);
console.log(url ? `Pinned in ${pinPath}; upload the zip so that it is served at ${url}` : `Pinned in ${pinPath} without a URL: pass --url once the host is ready`);
console.log(`sha256 ${manifest.sha256}`);
