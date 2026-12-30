// Kiểm tra ranh giới phụ thuộc giữa các crate trong workspace.
// Chạy: node scripts/check-boundaries.mjs
import { execFileSync } from "node:child_process";

const ALLOWED = {
  "sys-capture": [],
  "sys-ocr": [],
  "tracker-domain": [],
  "tracker-storage": ["tracker-domain"],
  "tracker-app": ["sys-capture", "sys-ocr", "tracker-domain", "tracker-storage"],
  "petit-tracker": ["tracker-app"],
};

const raw = execFileSync(
  "cargo",
  ["metadata", "--format-version", "1", "--no-deps", "--manifest-path", "src-tauri/Cargo.toml"],
  { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
);
const { packages } = JSON.parse(raw);
const members = new Set(packages.map((p) => p.name));
let failed = false;

for (const pkg of packages) {
  const allowed = ALLOWED[pkg.name];
  if (!allowed) {
    console.error(`Crate "${pkg.name}" chưa khai báo trong ALLOWED của scripts/check-boundaries.mjs`);
    failed = true;
    continue;
  }
  for (const dep of pkg.dependencies) {
    if (!members.has(dep.name)) continue;
    if (!allowed.includes(dep.name)) {
      console.error(`Vi phạm: "${pkg.name}" không được phụ thuộc "${dep.name}"`);
      failed = true;
    }
  }
}

if (failed) process.exit(1);
console.log("Ranh giới crate hợp lệ.");
