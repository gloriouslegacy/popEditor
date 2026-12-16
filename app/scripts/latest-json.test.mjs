// 실행: node --test app/scripts/latest-json.test.mjs (vitest 가 아니라 node 내장 시험 — 새 패키지 0)
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { fileURLToPath } from "node:url";
import { ASSET, buildLatest, checkEndpoint, parsePubkey } from "./latest-json.mjs";

const REPO = "gloriouslegacy/popEditor";
const SCRIPT = fileURLToPath(new URL("./latest-json.mjs", import.meta.url));
const CONF = fileURLToPath(new URL("../src-tauri/tauri.conf.json", import.meta.url));
const WIN = "popEditor_0.1.0_x64-setup.exe";
const LINUX = "popEditor_0.1.0_amd64.AppImage";

function artifacts(t, files) {
  const dir = mkdtempSync(join(tmpdir(), "latest-json-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const [name, body] of Object.entries(files)) writeFileSync(join(dir, name), body);
  return dir;
}

const wrap = (text) => Buffer.from(text).toString("base64");

// 시험 안에서만 쓰는 버림 Ed25519 키로 tauri signer 와 같은 꼴(minisign 텍스트를 base64 로 감쌈)을 만든다.
function throwawayKey(keyId = randomBytes(8)) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  const pubkey = wrap(`untrusted comment: minisign public key\n${Buffer.concat([Buffer.from("Ed"), keyId, raw]).toString("base64")}\n`);
  const signFile = (data, { alg = "ED", id = keyId, comment = "timestamp:1\tfile:x", signedComment = comment } = {}) => {
    const message = alg === "ED" ? createHash("blake2b512").update(data).digest() : Buffer.from(data);
    const sig = sign(null, message, privateKey);
    const global = sign(null, Buffer.concat([sig, Buffer.from(signedComment)]), privateKey);
    const box = Buffer.concat([Buffer.from(alg), id, sig]).toString("base64");
    return `${wrap(`untrusted comment: signature from tauri secret key\n${box}\ntrusted comment: ${comment}\n${global.toString("base64")}\n`)}\n`;
  };
  return { keyId, pubkey, signFile };
}

const KEY = throwawayKey();
const both = (key = KEY) => ({
  [WIN]: "exe",
  [`${WIN}.sig`]: key.signFile("exe"),
  [LINUX]: "elf",
  [`${LINUX}.sig`]: key.signFile("elf", { alg: "Ed" }),
});
const build = (dir, tag = "v0.1.0", extra = {}) => buildLatest({ repo: REPO, tag, dir, notes: "", pubkey: KEY.pubkey, ...extra });

test("두 서명 파일로 두 키·url·버전을 만든다", (t) => {
  const files = both();
  const dir = artifacts(t, files);
  const pubDate = new Date("2026-12-16T01:30:00Z");
  const latest = build(dir, "v0.1.0", { notes: "노트", pubDate });
  assert.equal(latest.version, "0.1.0");
  assert.equal(latest.notes, "노트");
  assert.equal(latest.pub_date, "2026-12-16T01:30:00.000Z");
  assert.deepEqual(Object.keys(latest.platforms).sort(), ["linux-x86_64", "windows-x86_64"]);
  assert.deepEqual(latest.platforms["windows-x86_64"], {
    signature: files[`${WIN}.sig`].trim(),
    url: `https://github.com/${REPO}/releases/download/v0.1.0/${WIN}`,
  });
  assert.deepEqual(latest.platforms["linux-x86_64"], {
    signature: files[`${LINUX}.sig`].trim(),
    url: `https://github.com/${REPO}/releases/download/v0.1.0/${LINUX}`,
  });
});

test("서명 파일이 하나 빠지면 실패", (t) => {
  for (const drop of [`${WIN}.sig`, `${LINUX}.sig`]) {
    const files = both();
    delete files[drop];
    const dir = artifacts(t, files);
    assert.throws(() => build(dir), new RegExp(`${drop.replace(/\./g, "\\.")} missing`));
  }
});

test("설치 파일이 없거나 둘이면 실패", (t) => {
  const none = both();
  delete none[LINUX];
  assert.throws(() => build(artifacts(t, none)), /\.AppImage count=0/);
  const two = { ...both(), "popEditor_0.1.0_x86-setup.exe": "exe" };
  assert.throws(() => build(artifacts(t, two)), /-setup\.exe count=2/);
});

test("태그와 파일 버전이 다르면 실패, 정식 꼴 vX.Y.Z 만 받음", (t) => {
  const dir = artifacts(t, both());
  assert.throws(() => build(dir, "v0.1.1"), /version mismatch expected=0\.1\.1/);
  for (const tag of ["0.1.0", "v0.1.0-rc.1", "v0.1", "v0.1.0 "]) assert.throws(() => build(dir, tag), /expected=vX\.Y\.Z/);
});

test("서명이 base64 가 아니면 실패", (t) => {
  const dir = artifacts(t, { ...both(), [`${LINUX}.sig`]: "not base64!" });
  assert.throws(() => build(dir), /not base64/);
});

test("서명 검증: 다른 키·바뀐 파일·다른 키 ID·바뀐 trusted comment·0바이트면 실패", (t) => {
  const other = throwawayKey(KEY.keyId);
  const cases = [
    [{ [`${WIN}.sig`]: other.signFile("exe") }, /setup\.exe\.sig signature invalid/],
    [{ [WIN]: "exe2" }, /setup\.exe\.sig signature invalid/],
    [{ [`${LINUX}.sig`]: KEY.signFile("elf", { alg: "Ed", id: randomBytes(8) }) }, /AppImage\.sig key id mismatch/],
    [{ [`${LINUX}.sig`]: KEY.signFile("elf", { signedComment: "timestamp:2" }) }, /AppImage\.sig trusted comment invalid/],
    [{ [LINUX]: "", [`${LINUX}.sig`]: KEY.signFile("") }, /AppImage empty/],
  ];
  for (const [change, error] of cases) assert.throws(() => build(artifacts(t, { ...both(), ...change })), error);
});

test("tauri.conf.json: endpoint 가 업로드 자산 latest.json 을 가리키고 pubkey 가 minisign Ed25519 꼴", () => {
  const conf = JSON.parse(readFileSync(CONF, "utf8"));
  assert.equal(ASSET, "latest.json");
  checkEndpoint(conf, REPO);
  assert.throws(() => checkEndpoint(conf, "someone/fork"), /expected=https:\/\/github\.com\/someone\/fork\//);
  assert.equal(parsePubkey(conf.plugins.updater.pubkey).keyId.length, 8);
});

test("CLI: 성공하면 latest.json 을 쓰고, 서명이 빠지면 종료 코드 1 에 파일 없음", (t) => {
  const conf = JSON.parse(readFileSync(CONF, "utf8"));
  conf.plugins.updater.pubkey = KEY.pubkey;
  const run = (dir, out) =>
    spawnSync(
      process.execPath,
      [SCRIPT, "--repo", REPO, "--tag", "v0.1.0", "--dir", dir, "--notes", join(dir, "notes.md"), "--conf", join(dir, "conf.json"), "--out", out],
      { encoding: "utf8" },
    );
  const extra = { "notes.md": "노트\n", "conf.json": JSON.stringify(conf) };
  const ok = artifacts(t, { ...both(), ...extra });
  const r = run(ok, join(ok, ASSET));
  assert.equal(r.status, 0, r.stderr);
  const latest = JSON.parse(readFileSync(join(ok, ASSET), "utf8"));
  assert.equal(latest.notes, "노트");
  assert.deepEqual(Object.keys(latest.platforms).sort(), ["linux-x86_64", "windows-x86_64"]);

  const files = { ...both(), ...extra };
  delete files[`${WIN}.sig`];
  const bad = artifacts(t, files);
  const f = run(bad, join(bad, ASSET));
  assert.equal(f.status, 1);
  assert.match(f.stderr, /^latest-json failed: .*\.sig missing/);
  assert.equal(existsSync(join(bad, ASSET)), false);
});
