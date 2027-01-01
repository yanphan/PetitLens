// Compiles the raw Petit Planet dataset into the item catalog the app ships with.
// Usage: node scripts/build-catalog.mjs [datasetDir] [outFile]
//   datasetDir defaults to data-raw/petit_planet_vi_dataset_ver1 (unzipped, not in Git)
//   outFile    defaults to src-tauri/resources/catalog.json
//
// Output rows match the `items` table: id, slug, name_vi, category, rarity,
// price, fish_soup, tags, codex_group, icon. `price` is the base sell price (1 star for fish),
// null when the item cannot be sold. `version` is a hash of the rows, so the app reloads
// the catalog only when its content actually changes.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";

const datasetDir = process.argv[2] ?? "data-raw/petit_planet_vi_dataset_ver1";
const outFile = process.argv[3] ?? "src-tauri/resources/catalog.json";

const load = (rel) => JSON.parse(readFileSync(join(datasetDir, "data", rel), "utf8"));

// Per-kind source files. `codex` marks the creature kinds tracked by the in-game codex.
const SOURCES = [
  { file: "creatures/fish.json", category: "fish", codex: true },
  { file: "creatures/insects.json", category: "insect", codex: true },
  { file: "creatures/seaside.json", category: "shore", codex: true },
  { file: "items/crops.json", category: "crop" },
  { file: "items/food.json", category: "food" },
  { file: "items/furniture.json", category: "furniture" },
  { file: "items/clothing.json", category: "clothing" },
  { file: "items/currencies.json", category: "currency" },
];

// all_items.json has no kind; derive a coarse category from its Vietnamese "Category" facet.
function categoryOfGeneric(group) {
  if (group === "Nguyên Liệu") return "material";
  if (group?.startsWith("Hạt Giống")) return "seed";
  if (group === "Cây hoa" || group === "Thực Vật") return "plant";
  if (group === "Thẻ Tạo") return "card";
  return "other";
}

const firstFacet = (r, key) => r.f?.[key]?.[0] ?? r.facts?.[key]?.[0] ?? null;

// Fish that fit a recipe slot asking for fish ("Cá ..."): the 125 species Súp Cá Theo
// Mùa (catch-of-the-day soup, two fish) accepts. Rays, pufferfish, sturgeon and a few
// others fit no such slot.
const fishDishes = new Set(
  load("crafting/cooking.json")
    .filter((d) => d.slots.some((s) => s.label.includes("Cá")))
    .map((d) => d.id),
);
const fitsFishSoup = (r) => (r.usedIn ?? []).some((u) => fishDishes.has(u.id));

function row(r, category, codex) {
  const tags = {};
  const group = firstFacet(r, "Category") ?? firstFacet(r, "Type");
  if (group) tags.group = group;
  const set = firstFacet(r, "Set");
  if (set) tags.set = set;
  if (Array.isArray(r.sources) && r.sources.length) tags.sources = r.sources;
  return {
    id: r.id,
    slug: r.slug ?? null,
    name_vi: r.name.trim(),
    category,
    rarity: r.rank ?? null,
    price: typeof r.price === "number" && r.price > 0 ? r.price : null,
    fish_soup: category === "fish" ? fitsFishSoup(r) : null,
    tags,
    codex_group: codex ? category : null,
    icon: r.icon ?? null,
  };
}

const items = new Map();
for (const { file, category, codex } of SOURCES) {
  for (const r of load(file)) items.set(r.id, row(r, category, codex ?? false));
}
// Generic list last, without overriding the more specific per-kind rows.
for (const r of load("items/all_items.json")) {
  if (!items.has(r.id)) items.set(r.id, row(r, categoryOfGeneric(firstFacet(r, "Category")), false));
}

const rows = [...items.values()].sort((a, b) => a.id - b.id);

const missing = rows.filter((r) => r.icon && !existsSync(join(datasetDir, r.icon)));
if (missing.length) {
  console.error(`${missing.length} icons missing from ${datasetDir}, e.g. ${missing[0].icon}`);
  process.exit(1);
}

const info = JSON.parse(readFileSync(join(datasetDir, "dataset_info.json"), "utf8"));
const body = JSON.stringify(rows);
const version = createHash("sha256").update(body).digest("hex").slice(0, 16);
const out = `{"version":"${version}","dataset":${JSON.stringify(`${info.name}@${info.version}`)},"count":${rows.length},"items":${body}}\n`;

mkdirSync(dirname(outFile), { recursive: true });
writeFileSync(outFile, out);

const byCategory = {};
for (const r of rows) byCategory[r.category] = (byCategory[r.category] ?? 0) + 1;
console.log(`Wrote ${outFile}: ${rows.length} items, ${(out.length / 1024).toFixed(0)} KiB, version ${version}`);
console.log(byCategory);
