// 실행: node --test app/scripts/notices/notices.test.mjs (F27 T27.2 판정 규칙 — 가짜 lock·metadata 로, T27.3 lock 지문 검사)
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readLicense } from "./generate.mjs";
import { applyOverrides, cargoShipped, groupTexts, licenseFiles, lockFingerprint, npmProduction } from "./rules.mjs";

test("npm: 운영 의존 전부, dev·devOptional·루트는 0", () => {
  const lock = {
    lockfileVersion: 3,
    packages: {
      "": { name: "app", version: "0.0.0" },
      "node_modules/react": { version: "19.0.0" },
      "node_modules/@scope/lib": { version: "1.2.0" },
      "node_modules/@scope/lib/node_modules/inner": { version: "2.0.0" },
      "node_modules/alias": { name: "real-name", version: "3.0.0" },
      "node_modules/vite": { version: "7.0.0", dev: true },
      "node_modules/fsevents": { version: "2.3.3", devOptional: true, optional: true },
    },
  };
  assert.deepEqual(npmProduction(lock), [
    { kind: "npm", name: "@scope/lib", version: "1.2.0", dir: "node_modules/@scope/lib" },
    { kind: "npm", name: "inner", version: "2.0.0", dir: "node_modules/@scope/lib/node_modules/inner" },
    { kind: "npm", name: "react", version: "19.0.0", dir: "node_modules/react" },
    { kind: "npm", name: "real-name", version: "3.0.0", dir: "node_modules/alias" },
  ]);
});

test("npm: node_modules/ 밖·`..` 이 든 운영 항목은 실패, 개발 항목은 보지 않음", () => {
  const lockWith = (dir, entry = { version: "1.0.0" }) => ({ lockfileVersion: 3, packages: { "": {}, [dir]: entry } });
  for (const dir of ["lib/x", "/abs/node_modules/x", "node_modules/../src", "node_modules/a\\..\\..\\x"]) {
    assert.throws(() => npmProduction(lockWith(dir)), /outside node_modules\//, dir);
  }
  assert.deepEqual(npmProduction(lockWith("packages/tool", { version: "1.0.0", dev: true })), []);
});

test("npm: packages 칸이 없는 lock 은 실패", () => {
  assert.throws(() => npmProduction({ lockfileVersion: 1, dependencies: {} }), /lockfileVersion 3/);
});

const NORMAL = [{ kind: null, target: null }];
const BUILD = [{ kind: "build", target: null }];
const DEV = [{ kind: "dev", target: null }];

function pkg(name, { procMacro = false, license = "MIT", licenseFile = null } = {}) {
  return {
    id: `${name}-id`,
    name,
    version: "1.0.0",
    license,
    license_file: licenseFile,
    manifest_path: `/reg/${name}/Cargo.toml`,
    targets: [{ kind: [procMacro ? "proc-macro" : "lib"] }],
  };
}

function metadata(packages, edges, members = ["app-id"]) {
  const deps = (id) => (edges[id] ?? []).map(([to, kinds]) => ({ pkg: `${to}-id`, dep_kinds: kinds }));
  return {
    packages,
    workspace_members: members,
    resolve: { root: "app-id", nodes: packages.map((p) => ({ id: p.id, deps: deps(p.id) })) },
  };
}

test("cargo: normal 간선만, 빌드·dev·proc-macro(그 아래 포함)·레포 크레이트 제외, 대상 합집합", () => {
  const names = ["app", "core", "serde", "cc", "tempfile", "derive", "syn", "shared", "winonly", "linuxonly"];
  const all = Object.fromEntries(names.map((n) => [n, pkg(n, { procMacro: n === "derive" })]));
  const common = {
    "app-id": [["core", NORMAL], ["serde", NORMAL], ["cc", BUILD], ["tempfile", DEV], ["derive", NORMAL]],
    "core-id": [["shared", [...DEV, ...NORMAL]]],
    "derive-id": [["syn", NORMAL]],
  };
  const members = ["app-id", "core-id"];
  const win = metadata(Object.values(all), { ...common, "serde-id": [["winonly", NORMAL]] }, members);
  const linux = metadata(Object.values(all), { ...common, "serde-id": [["linuxonly", NORMAL]] }, members);
  const shipped = cargoShipped([win, linux]);
  assert.deepEqual(
    shipped.map((p) => p.name),
    ["linuxonly", "serde", "shared", "winonly"],
  );
  assert.deepEqual(shipped[1], {
    kind: "cargo",
    name: "serde",
    version: "1.0.0",
    license: "MIT",
    licenseFile: undefined,
    dir: "/reg/serde",
  });
});

test("cargo: resolve.root 가 없으면 실패", () => {
  const meta = metadata([pkg("app")], {});
  meta.resolve.root = null;
  assert.throws(() => cargoShipped([meta]), /resolve\.root/);
});

test("라이선스 파일: 루트의 LICENSE·LICENCE·COPYING·NOTICE·UNLICENSE 류 전부, .spdx 제외, license_file 더함", () => {
  const names = ["Cargo.toml", "LICENSE-MIT", "license-apache.md", "LICENCE", "COPYING", "NOTICE.txt", "UNLICENSE", "LICENSE.spdx", "README.md", "src"];
  assert.deepEqual(licenseFiles(names), ["COPYING", "LICENCE", "LICENSE-MIT", "NOTICE.txt", "UNLICENSE", "license-apache.md"]);
  assert.deepEqual(licenseFiles(["README.md"], "legal/TERMS.txt"), ["legal/TERMS.txt"]);
  assert.deepEqual(licenseFiles(["LICENSE"], "LICENSE"), ["LICENSE"]);
  assert.deepEqual(licenseFiles(["README.md"]), []);
});

const mit = (name) => ({ name: "LICENSE", text: `MIT License\nCopyright ${name}\n` });

test("override: 원문 없는 패키지를 다른 패키지 원문·지정 파일·텍스트 파일로 채움", () => {
  const pkgs = [
    { kind: "cargo", name: "alloc-no-stdlib", version: "2.0.4", license: "BSD-3-Clause", files: [mit("a")] },
    { kind: "cargo", name: "alloc-stdlib", version: "0.2.4", license: "BSD-3-Clause", files: [] },
    { kind: "cargo", name: "alloc-stdlib", version: "0.3.0", license: "BSD-3-Clause", files: [] },
    { kind: "cargo", name: "dual", version: "1.0.0", license: "MIT OR Apache-2.0", files: [mit("d"), { name: "LICENSE-APACHE", text: "Apache" }] },
    { kind: "cargo", name: "krilla", version: "0.4.0", license: "MIT OR Apache-2.0", files: [] },
    { kind: "cargo", name: "dlopen2", version: "0.8.2", license: "MIT", files: [] },
    { kind: "npm", name: "nolicense", version: "1.0.0", files: [mit("n")] },
  ];
  const overrides = {
    "cargo:alloc-stdlib": { from: "cargo:alloc-no-stdlib" },
    "cargo:krilla": { from: "cargo:dual", file: "LICENSE-APACHE" },
    "cargo:dlopen2": { text: "texts/dlopen2-LICENSE.txt" },
    "npm:nolicense": { license: "ISC" },
  };
  const read = (path) => ({ "texts/dlopen2-LICENSE.txt": "dlopen2 MIT" })[path];
  const out = applyOverrides(pkgs, overrides, read);
  assert.deepEqual(out[1].files, [mit("a")]);
  assert.deepEqual(out[2].files, [mit("a")]);
  assert.deepEqual(out[4].files, [{ name: "LICENSE-APACHE", text: "Apache" }]);
  assert.deepEqual(out[5].files, [{ name: "texts/dlopen2-LICENSE.txt", text: "dlopen2 MIT" }]);
  assert.equal(out[6].license, "ISC");
  assert.equal(out[0], pkgs[0]);
});

test("못 찾으면 실패: override 없음·채우지 못한 override·쓰이지 않은 override 를 모두 나열", () => {
  const pkgs = [
    { kind: "npm", name: "nofile", version: "1.0.0", license: "MIT", files: [] },
    { kind: "cargo", name: "nolicense", version: "2.0.0", files: [mit("x")] },
    { kind: "cargo", name: "badfrom", version: "3.0.0", license: "MIT", files: [] },
    { kind: "cargo", name: "ok", version: "1.0.0", license: "MIT", files: [mit("ok")] },
  ];
  const overrides = { "cargo:badfrom": { from: "cargo:absent" }, "cargo:ok": { from: "cargo:ok" }, "npm:gone": { license: "MIT" } };
  assert.throws(
    () => applyOverrides(pkgs, overrides, () => assert.fail("readText 를 부르지 않음")),
    (err) => {
      for (const line of [
        "license not found: npm:nofile 1.0.0",
        "license not found: cargo:nolicense 2.0.0",
        "license not found: cargo:badfrom 3.0.0",
        "unused override: cargo:ok",
        "unused override: npm:gone",
      ]) {
        assert.ok(err.message.includes(line), line);
      }
      return true;
    },
  );
});

test("override: text 가 texts/ 밑이 아니면 readText 전에 실패", () => {
  const pkgs = [{ kind: "cargo", name: "x", version: "1.0.0", license: "MIT", files: [] }];
  for (const text of ["../generate.mjs", "/etc/passwd", "texts/../overrides.json", "other/LICENSE"]) {
    const overrides = { "cargo:x": { text } };
    assert.throws(() => applyOverrides(pkgs, overrides, () => assert.fail("readText 를 부르지 않음")), /under texts\//, text);
  }
});

// 임시 폴더에 pkg/(패키지)·outer/(밖) 를 두고 readLicense 를 부른다. 오류 문구에 임시 폴더 절대 경로가 없어야 한다.
function withPkgDir(run) {
  const root = mkdtempSync(join(tmpdir(), "notices-pkg-"));
  try {
    const pkgDir = join(root, "pkg");
    mkdirSync(join(root, "outer"), { recursive: true });
    mkdirSync(pkgDir);
    writeFileSync(join(root, "outer", "secret.txt"), "secret");
    writeFileSync(join(pkgDir, "LICENSE"), "MIT");
    const reject = (name, pattern) =>
      assert.throws(() => readLicense(pkgDir, name, "cargo:x-1.0.0"), (err) => {
        assert.match(err.message, pattern, name);
        assert.ok(!err.message.includes(root), `절대 경로 없음: ${name}`);
        return true;
      });
    run({ root, pkgDir, reject });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("라이선스 읽기: 패키지 폴더 안 일반 파일만 — `..`·절대 경로·링크·중간 폴더 링크는 실패", () => {
  withPkgDir(({ root, pkgDir, reject }) => {
    assert.equal(readLicense(pkgDir, "LICENSE", "cargo:x-1.0.0"), "MIT");
    reject("../outer/secret.txt", /outside its folder/);
    reject("sub/../../outer/secret.txt", /outside its folder/);
    reject(join(root, "outer", "secret.txt"), /outside its folder/);
    reject(".", /outside its folder/);
    symlinkSync(join(root, "outer", "secret.txt"), join(pkgDir, "LICENSE-LINK"));
    reject("LICENSE-LINK", /not a regular file/);
    symlinkSync(join(root, "outer"), join(pkgDir, "legal"));
    reject("legal/secret.txt", /outside its folder/);
    mkdirSync(join(pkgDir, "dir"));
    reject("dir", /not a regular file/);
    reject("MISSING", /cannot read cargo:x-1\.0\.0\/MISSING/);
  });
});

test("라이선스 읽기: 256 KiB 는 읽고 넘으면 실패", () => {
  withPkgDir(({ pkgDir, reject }) => {
    writeFileSync(join(pkgDir, "LICENSE-MAX"), "a".repeat(256 * 1024));
    assert.equal(readLicense(pkgDir, "LICENSE-MAX", "cargo:x-1.0.0").length, 256 * 1024);
    writeFileSync(join(pkgDir, "LICENSE-BIG"), "a".repeat(256 * 1024 + 1));
    reject("LICENSE-BIG", /over 262144 bytes/);
  });
});

test("묶기: CRLF·줄 끝 공백·끝 빈 줄만 다른 원문은 한 번, 패키지의 원문 여럿은 모두(M2)", () => {
  const pkgs = [
    { name: "a", version: "1.0", files: [{ name: "LICENSE-MIT", text: "MIT\r\nCopyright X  \r\n\r\n" }, { name: "LICENSE-APACHE", text: "Apache" }] },
    { name: "b", version: "2.3", files: [{ name: "LICENSE", text: "MIT\nCopyright X\n" }] },
    { name: "b", version: "2.3", files: [{ name: "LICENSE.md", text: "MIT\nCopyright X" }] },
    { name: "c", version: "0.1", files: [{ name: "LICENSE", text: "MIT\nCopyright Y\n" }] },
    { name: "d", version: "1.0", files: [{ name: "LICENSE", text: "  Apache" }] },
  ];
  assert.deepEqual(groupTexts(pkgs), [
    { text: "MIT\nCopyright X", usedBy: ["a 1.0", "b 2.3"] },
    { text: "Apache", usedBy: ["a 1.0"] },
    { text: "MIT\nCopyright Y", usedBy: ["c 0.1"] },
    { text: "  Apache", usedBy: ["d 1.0"] },
  ]);
});

const REGISTRY = 'source = "registry+https://github.com/rust-lang/crates.io-index"';
const fakeNpmLock = (react = "19.0.0", vite = "7.0.0") =>
  JSON.stringify(
    {
      lockfileVersion: 3,
      packages: {
        "": { name: "app", version: "0.0.1" },
        "node_modules/react": { version: react },
        "node_modules/vite": { version: vite, dev: true },
      },
    },
    null,
    2,
  );
const fakeCargoLock = (app = "0.0.1", serde = "1.0.0") =>
  `version = 4\n\n[[package]]\nname = "app"\nversion = "${app}"\ndependencies = [\n "serde",\n]\n\n` +
  `[[package]]\nname = "serde"\nversion = "${serde}"\n${REGISTRY}\n`;
const crlf = (text) => text.replace(/\n/g, "\r\n");

test("lock 지문: 꼴 · CRLF·레포 크레이트 버전·npm 개발 의존에는 그대로 · 운영 항목 한 글자에는 그쪽만 바뀜", () => {
  const base = lockFingerprint(fakeNpmLock(), fakeCargoLock());
  assert.match(base, /^lock-fingerprint npm=[0-9a-f]{16} cargo=[0-9a-f]{16}$/);
  assert.equal(lockFingerprint(crlf(fakeNpmLock()), crlf(fakeCargoLock())), base);
  assert.equal(lockFingerprint(fakeNpmLock("19.0.0", "7.0.1"), fakeCargoLock("0.0.2")), base);
  const [, npm, cargo] = base.split(" ");
  const npmBumped = lockFingerprint(fakeNpmLock("19.0.1"), fakeCargoLock()).split(" ");
  assert.notEqual(npmBumped[1], npm);
  assert.equal(npmBumped[2], cargo);
  const cargoBumped = lockFingerprint(fakeNpmLock(), fakeCargoLock("0.0.1", "1.0.1")).split(" ");
  assert.equal(cargoBumped[1], npm);
  assert.notEqual(cargoBumped[2], cargo);
});

test("lock 지문: source 있는 [[package]] 가 없는 Cargo.lock 은 실패", () => {
  assert.throws(() => lockFingerprint(fakeNpmLock(), "version = 4\n"), /Cargo\.lock/);
});

const APP = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const CHECK = join(APP, "scripts", "notices", "check.mjs");
const CHECKED = ["package-lock.json", "src-tauri/Cargo.lock", "src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt"];
const runCheck = (...args) => spawnSync(process.execPath, [CHECK, ...args], { encoding: "utf8", timeout: 60_000 });

// 실제 레포 lock·고지 파일을 임시 폴더에 edit(이름, 글) 을 거쳐 복사하고 그 폴더로 check 를 돌린다.
function checkCopy(edit = (_name, text) => text) {
  const dir = mkdtempSync(join(tmpdir(), "notices-check-"));
  try {
    for (const name of CHECKED) {
      mkdirSync(dirname(join(dir, name)), { recursive: true });
      writeFileSync(join(dir, name), edit(name, readFileSync(join(APP, name), "utf8")));
    }
    const result = runCheck(dir);
    assert.ok(!`${result.stdout}${result.stderr}`.includes(dir), "출력에 절대 경로 없음");
    return result;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const insertNine = (text, at) => `${text.slice(0, at)}9${text.slice(at)}`;
const VERSION_NPM = '"version": "';
const VERSION_CARGO = 'version = "';

test("check: 실제 레포 lock 과 고지 파일이 맞음", () => {
  const result = runCheck();
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /^notices:check ok lock-fingerprint npm=/);
});

test("check: 임시 사본 — 안 바뀌면 통과, lock·고지 파일을 CRLF 로 바꿔도 통과", () => {
  assert.equal(checkCopy().status, 0);
  const result = checkCopy((_name, text) => crlf(text));
  assert.equal(result.status, 0, result.stderr);
});

test("check: package-lock 운영 의존 버전 한 글자 바뀌면 실패 + npm run notices 안내", () => {
  const result = checkCopy((name, text) => {
    if (name !== "package-lock.json") return text;
    const { dir } = npmProduction(JSON.parse(text))[0];
    return insertNine(text, text.indexOf(VERSION_NPM, text.indexOf(`"${dir}": {`)) + VERSION_NPM.length);
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /does not match the lock files — run npm run notices/);
});

test("check: Cargo.lock 레지스트리 크레이트 버전 한 글자 바뀌면 실패", () => {
  const result = checkCopy((name, text) => {
    if (name !== "src-tauri/Cargo.lock") return text;
    return insertNine(text, text.lastIndexOf(VERSION_CARGO, text.indexOf("\nsource = ")) + VERSION_CARGO.length);
  });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /does not match the lock files/);
});
