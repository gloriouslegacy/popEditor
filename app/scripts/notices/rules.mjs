// 오픈 소스 고지 판정 규칙(F27, 구조안 s9 §4-1). 파일·명령을 직접 읽지 않는 순수 함수만 둔다 — 읽기는 generate.mjs.
import { createHash } from "node:crypto";
import { dirname, isAbsolute, relative, resolve, sep } from "node:path";

const LICENSE_NAME = /^(licen[cs]e|copying|notice|unlicense)/i;
const NODE_MODULES = "node_modules/";
const TEXTS = "texts/";

const under = (prefix, path) => path.startsWith(prefix) && !path.split(/[\\/]/).includes("..");

// root 안이면 resolve 한 경로, 밖(`..`·절대 경로)이면 실패. 경로는 오류에 남기지 않는다 — 절대 경로가 들어올 수 있다.
export function inside(root, path, what) {
  const full = resolve(root, path);
  const rel = relative(root, full);
  if (!rel || isAbsolute(rel) || rel.split(sep)[0] === "..") throw new Error(`${what} is outside its folder`);
  return full;
}

const byNameVersion = (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version);

// package-lock v3 의 `packages` 에서 루트("")와 dev·devOptional 항목을 뺀 운영 의존. dir 은 lock 키(app 기준 상대 경로).
export function npmProduction(lock) {
  if (!lock?.packages) throw new Error("package-lock has no `packages` (lockfileVersion 3 required)");
  const seen = new Map();
  for (const [dir, entry] of Object.entries(lock.packages)) {
    if (dir === "" || entry.dev || entry.devOptional) continue;
    if (!under(NODE_MODULES, dir)) throw new Error("package-lock has a production entry outside node_modules/");
    const name = entry.name ?? dir.slice(dir.lastIndexOf(NODE_MODULES) + NODE_MODULES.length);
    const key = `${name}@${entry.version}`;
    if (!seen.has(key)) seen.set(key, { kind: "npm", name, version: entry.version, dir });
  }
  return [...seen.values()].sort(byNameVersion);
}

const isProcMacro = (pkg) => pkg.targets.some((t) => t.kind.includes("proc-macro"));

// `cargo metadata --filter-platform` 결과들(대상마다 하나)의 합집합. resolve.root 에서 normal(kind null) 간선만 따라가고,
// proc-macro 는 바이너리에 안 들어가 그 아래로도 가지 않는다. 레포 크레이트(workspace_members)는 지나가되 넣지 않는다.
export function cargoShipped(metadatas) {
  const out = new Map();
  for (const meta of metadatas) {
    if (!meta.resolve?.root) throw new Error("cargo metadata has no resolve.root");
    const pkgs = new Map(meta.packages.map((p) => [p.id, p]));
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const members = new Set(meta.workspace_members);
    const visited = new Set();
    const stack = [meta.resolve.root];
    while (stack.length) {
      const id = stack.pop();
      if (visited.has(id)) continue;
      visited.add(id);
      const pkg = pkgs.get(id);
      if (isProcMacro(pkg)) continue;
      if (!members.has(id) && !out.has(id)) {
        out.set(id, {
          kind: "cargo",
          name: pkg.name,
          version: pkg.version,
          license: pkg.license ?? undefined,
          licenseFile: pkg.license_file ?? undefined,
          dir: dirname(pkg.manifest_path),
        });
      }
      for (const dep of nodes.get(id).deps) {
        if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
      }
    }
  }
  return [...out.values()].sort(byNameVersion);
}

// 패키지 루트의 파일 이름 중 라이선스 원문(.spdx 제외) + Cargo license_file. 여럿이면 전부(M2 — 고르지 않음).
export function licenseFiles(fileNames, licenseFile) {
  const picked = fileNames.filter((n) => LICENSE_NAME.test(n) && !/\.spdx$/i.test(n));
  if (licenseFile && !picked.includes(licenseFile)) picked.push(licenseFile);
  return picked.sort();
}

const keyOf = (pkg) => `${pkg.kind}:${pkg.name}`;
const label = (pkg) => `${keyOf(pkg)} ${pkg.version}`;

// pkgs: { kind, name, version, license?, files: { name, text }[] }. 라이선스 식이나 원문이 없는 패키지는 overrides
// (`<kind>:<name>` → { license?, from?: "<kind>:<name>", file?: 원문 이름, text?: 파일 경로 }) 로 채우고,
// text 는 readText(경로)로 읽는다. 채우지 못한 패키지·쓰이지 않은 override 가 있으면 실패한다(빈 칸으로 안 넘어감).
export function applyOverrides(pkgs, overrides, readText) {
  const byKey = new Map(pkgs.map((p) => [keyOf(p), p]));
  const used = new Set();
  const missing = [];
  const result = pkgs.map((pkg) => {
    if (pkg.license && pkg.files.length) return pkg;
    const o = overrides[keyOf(pkg)];
    if (!o) {
      missing.push(label(pkg));
      return pkg;
    }
    used.add(keyOf(pkg));
    const license = pkg.license || o.license;
    const files = pkg.files.length ? pkg.files : overrideFiles(o, byKey, readText);
    if (!license || !files.length) missing.push(label(pkg));
    return { ...pkg, license, files };
  });
  const unused = Object.keys(overrides).filter((k) => !used.has(k));
  if (missing.length || unused.length) {
    const lines = [
      ...missing.map((m) => `license not found: ${m}`),
      ...unused.map((k) => `unused override: ${k}`),
    ];
    throw new Error(`notices: add or fix overrides.json\n${lines.join("\n")}`);
  }
  return result;
}

function overrideFiles(o, byKey, readText) {
  if (o.text && !under(TEXTS, o.text)) throw new Error("overrides.json: `text` must be a path under texts/");
  if (o.text) return [{ name: o.text, text: readText(o.text) }];
  const files = byKey.get(o.from)?.files ?? [];
  return o.file ? files.filter((f) => f.name === o.file) : files;
}

const digest = (items) => createHash("sha256").update(items.sort().join("\n")).digest("hex").slice(0, 16);

function cargoFields(block) {
  const out = {};
  for (const line of block.split(/\r?\n/)) {
    const m = /^(name|version|source) = "(.*)"\s*$/.exec(line);
    if (m) out[m[1]] = m[2];
  }
  return out;
}

// 고지 머리 줄(T27.3, 구조안 s9 §4-3). npm = 운영 의존 `이름@버전`, cargo = Cargo.lock 의 source 있는 [[package]] `이름@버전`
// — 레포 크레이트는 source 가 없어 빠진다(버전 올림마다 다시 만들지 않게). 글이 아니라 항목을 해시해 줄바꿈 차이에 흔들리지 않는다.
export function lockFingerprint(npmLockText, cargoLockText) {
  const npm = npmProduction(JSON.parse(npmLockText)).map((p) => `${p.name}@${p.version}`);
  const cargo = cargoLockText
    .split("[[package]]")
    .slice(1)
    .map(cargoFields)
    .filter((f) => f.source)
    .map((f) => `${f.name}@${f.version}`);
  if (!cargo.length) throw new Error("Cargo.lock has no [[package]] with source");
  return `lock-fingerprint npm=${digest(npm)} cargo=${digest(cargo)}`;
}

// 줄바꿈 CRLF→LF·줄 끝 공백·끝 빈 줄을 지운 뒤 같은 원문은 한 번만. 순서는 처음 나온 순서(pkgs 를 이름·버전 순으로 넘김).
export function groupTexts(pkgs) {
  const groups = new Map();
  for (const pkg of pkgs) {
    for (const file of pkg.files) {
      const text = file.text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trimEnd();
      const group = groups.get(text) ?? groups.set(text, { text, usedBy: [] }).get(text);
      const who = `${pkg.name} ${pkg.version}`;
      if (!group.usedBy.includes(who)) group.usedBy.push(who);
    }
  }
  return [...groups.values()];
}
