// 오픈 소스 고지 생성(F27, 구조안 s9 §4). 실행: app/ 에서 `npm run notices`. 설치된 node_modules 와 cargo 레지스트리 원본이
// 있어야 해서 로컬에서만 돈다. 출력·오류 문구에 절대 경로(홈 폴더)를 남기지 않는다 — 패키지 이름·app 기준 상대 이름만.
import { execFileSync } from "node:child_process";
import { lstatSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { applyOverrides, cargoShipped, groupTexts, inside, licenseFiles, lockFingerprint, npmProduction } from "./rules.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const APP = join(HERE, "..", "..");
const TAURI = join(APP, "src-tauri");
const FONTS = join(TAURI, "resources", "fonts");
const OUT_NAME = "src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt";
const TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];
const HEAVY = "=".repeat(80);
const LIGHT = "-".repeat(80);
const LICENSE_MAX_BYTES = 256 * 1024;

function read(path, label) {
  try {
    return readFileSync(path, "utf8");
  } catch (cause) {
    throw new Error(`cannot read ${label}`, { cause });
  }
}

function list(dir, label) {
  try {
    return readdirSync(dir, { withFileTypes: true }).filter((d) => !d.isDirectory()).map((d) => d.name);
  } catch (cause) {
    throw new Error(`cannot list ${label}`, { cause });
  }
}

// dir 안의 일반 파일만 읽는다(링크·폴더 밖·상한 초과는 실패). realpath 로 다시 재서 중간 폴더 링크로 나가는 것도 막는다.
// name 은 inside 를 지난 뒤에만 오류에 남긴다 — cargo license_file 은 절대 경로일 수 있다.
export function readLicense(dir, name, label) {
  const what = `${label} license file`;
  const path = inside(dir, name, what);
  const where = `${label}/${name}`;
  let stat;
  let real;
  try {
    stat = lstatSync(path);
    real = [realpathSync(dir), realpathSync(path)];
  } catch (cause) {
    throw new Error(`cannot read ${where}`, { cause });
  }
  if (!stat.isFile()) throw new Error(`${where} is not a regular file (links are refused)`);
  if (stat.size > LICENSE_MAX_BYTES) throw new Error(`${where} is over ${LICENSE_MAX_BYTES} bytes`);
  inside(...real, what);
  return read(path, where);
}

function withFiles(pkg, dir, label) {
  const names = list(dir, label);
  const files = licenseFiles(names, pkg.licenseFile).map((name) => ({ name, text: readLicense(dir, name, label) }));
  return { kind: pkg.kind, name: pkg.name, version: pkg.version, license: pkg.license, files };
}

function npmPackages(lockText) {
  return npmProduction(JSON.parse(lockText)).map((p) => {
    const meta = JSON.parse(read(join(APP, p.dir, "package.json"), `${p.dir}/package.json`));
    if (meta.version !== p.version) {
      throw new Error(`${p.dir} is ${meta.version}, package-lock says ${p.version} — run npm ci`);
    }
    const license = typeof meta.license === "string" ? meta.license : undefined;
    return withFiles({ ...p, license }, join(APP, p.dir), p.dir);
  });
}

function cargoPackages() {
  const metas = TARGETS.map((target) => {
    const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", target];
    const options = { cwd: TAURI, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, timeout: 600_000, stdio: ["ignore", "pipe", "pipe"] };
    try {
      return JSON.parse(execFileSync("cargo", args, options));
    } catch (cause) {
      throw new Error(`cargo ${args.join(" ")} failed in src-tauri — run it there to see why`, { cause });
    }
  });
  return cargoShipped(metas).map((p) => withFiles(p, p.dir, `cargo:${p.name}-${p.version}`));
}

const tidy = (text) => text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trimEnd();
const byCodeUnit = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

function render(fingerprint, pkgs, groups) {
  const fonts = list(FONTS, "src-tauri/resources/fonts").filter((n) => /^OFL-.*\.txt$/.test(n)).sort(byCodeUnit);
  if (!fonts.length) throw new Error("no OFL-*.txt in src-tauri/resources/fonts");
  const assets = [
    tidy(read(join(HERE, "app-assets.en.txt"), "scripts/notices/app-assets.en.txt")),
    ...fonts.map((n) => `${LIGHT}\n${n}\n${LIGHT}\n\n${tidy(read(join(FONTS, n), `src-tauri/resources/fonts/${n}`))}`),
  ];
  const rows = pkgs.map((p) => `${p.kind.padEnd(6)}${p.name} ${p.version}  ${p.license}`);
  const texts = groups.map((g) => `${LIGHT}\nUsed by: ${g.usedBy.join(", ")}\n${LIGHT}\n\n${g.text}`);
  return [
    `${fingerprint}\nTHIRD-PARTY SOFTWARE NOTICES`,
    "This application includes the third-party software and assets listed below.",
    `${HEAVY}\nAPPLICATION ASSETS\n${HEAVY}\n\n${assets.join("\n\n")}`,
    `${HEAVY}\nPACKAGES (${pkgs.length})\n${HEAVY}\n\n${rows.join("\n")}`,
    `${HEAVY}\nLICENSE TEXTS (${groups.length})\n${HEAVY}\n\n${texts.join("\n\n")}`,
  ].join("\n\n") + "\n";
}

function writeAtomic(text) {
  const out = join(APP, OUT_NAME);
  const tmp = `${out}.tmp`;
  try {
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(tmp, text);
    renameSync(tmp, out);
  } catch (cause) {
    throw new Error(`cannot write ${OUT_NAME}`, { cause });
  } finally {
    rmSync(tmp, { force: true });
  }
}

function main() {
  const overrides = JSON.parse(read(join(HERE, "overrides.json"), "scripts/notices/overrides.json"));
  const npmLock = read(join(APP, "package-lock.json"), "package-lock.json");
  const fingerprint = lockFingerprint(npmLock, read(join(TAURI, "Cargo.lock"), "src-tauri/Cargo.lock"));
  const found = [...npmPackages(npmLock), ...cargoPackages()];
  const pkgs = applyOverrides(found, overrides, (p) => readLicense(HERE, p, "scripts/notices")).sort(
    (a, b) => byCodeUnit(a.name, b.name) || byCodeUnit(a.version, b.version) || byCodeUnit(a.kind, b.kind),
  );
  const groups = groupTexts(pkgs);
  const text = render(fingerprint, pkgs, groups);
  writeAtomic(text);
  const npm = pkgs.filter((p) => p.kind === "npm").length;
  process.stdout.write(
    `notices: wrote ${OUT_NAME} bytes=${Buffer.byteLength(text)} npm=${npm} cargo=${pkgs.length - npm} texts=${groups.length}\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main();
  } catch (err) {
    const code = err.cause?.code ? ` (${err.cause.code})` : "";
    process.stderr.write(`notices failed: ${err.message}${code}\n`);
    process.exitCode = 1;
  }
}
