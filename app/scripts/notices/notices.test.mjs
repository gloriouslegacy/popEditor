// 실행: node --test app/scripts/notices/notices.test.mjs (F27 T27.2 판정 규칙 — 가짜 lock·metadata 로)
import { test } from "node:test";
import assert from "node:assert/strict";
import { applyOverrides, cargoShipped, groupTexts, licenseFiles, npmProduction } from "./rules.mjs";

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
