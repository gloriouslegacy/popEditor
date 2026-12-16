// release.yml publish job 이 두 OS artifact 의 서명 파일로 updater 피드 latest.json 을 조립한다(docs/nav-drafts/s7-structure.md §5-2 R-A).
// 사용: node app/scripts/latest-json.mjs --repo <owner/repo> --tag <vX.Y.Z> --dir <artifact 폴더> --notes <노트.md> --conf <tauri.conf.json> --out <latest.json>
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync, renameSync } from "node:fs";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

export const ASSET = "latest.json";
const TARGETS = [
  ["windows-x86_64", "-setup.exe"],
  ["linux-x86_64", ".AppImage"],
];

// 사전 릴리스 태그는 받지 않는다(정식 릴리스만 latest 가 되므로).
export function versionOf(tag) {
  const m = /^v(\d+\.\d+\.\d+)$/.exec(tag);
  if (!m) throw new Error(`tag=${tag} expected=vX.Y.Z`);
  return m[1];
}

function base64(text, what) {
  if (!/^[A-Za-z0-9+/]+=*$/.test(text)) throw new Error(`${what} not base64`);
  return Buffer.from(text, "base64");
}

// pubkey·.sig 는 minisign 텍스트를 base64 로 한 번 더 감싼 꼴이다(tauri signer).
const minisignLines = (wrapped, what) => base64(wrapped.trim(), what).toString("utf8").trimEnd().split(/\r?\n/);

export function parsePubkey(wrapped) {
  const [comment, line] = minisignLines(wrapped, "pubkey");
  const raw = base64(line ?? "", "pubkey key");
  if (!comment.startsWith("untrusted comment:") || raw.length !== 42 || raw.toString("latin1", 0, 2) !== "Ed")
    throw new Error("pubkey not minisign Ed25519");
  const x = raw.subarray(10).toString("base64url");
  return { keyId: raw.subarray(2, 10), key: createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x }, format: "jwk" }) };
}

// minisign 검증: 알고리즘 Ed(파일 그대로)·ED(BLAKE2b-512 사전 해시), 키 ID, 전역 서명(서명 || trusted comment).
export function verifyMinisign(pub, wrapped, data, what) {
  if (data.length === 0) throw new Error(`file=${what} empty`);
  const [comment, line, trusted, globalLine] = minisignLines(wrapped, `file=${what}.sig`);
  const raw = base64(line ?? "", `file=${what}.sig signature`);
  const global = base64(globalLine ?? "", `file=${what}.sig global signature`);
  const alg = raw.toString("latin1", 0, 2);
  const prefix = "trusted comment: ";
  if (!comment.startsWith("untrusted comment:") || !trusted?.startsWith(prefix) || raw.length !== 74 || global.length !== 64 || !["Ed", "ED"].includes(alg))
    throw new Error(`file=${what}.sig not minisign`);
  if (!raw.subarray(2, 10).equals(pub.keyId)) throw new Error(`file=${what}.sig key id mismatch`);
  const sig = raw.subarray(10);
  const message = alg === "ED" ? createHash("blake2b512").update(data).digest() : data;
  if (!verify(null, message, pub.key, sig)) throw new Error(`file=${what}.sig signature invalid`);
  const signedComment = Buffer.concat([sig, Buffer.from(trusted.slice(prefix.length), "utf8")]);
  if (!verify(null, signedComment, pub.key, global)) throw new Error(`file=${what}.sig trusted comment invalid`);
}

// 앱이 읽는 피드 주소와 이 스크립트가 만드는 자산 이름이 어긋나면 공개 뒤 업데이트가 조용히 끊긴다.
export function checkEndpoint(conf, repo) {
  const want = `https://github.com/${repo}/releases/latest/download/${ASSET}`;
  const got = conf?.plugins?.updater?.endpoints ?? [];
  if (got.length !== 1 || got[0] !== want) throw new Error(`updater endpoints=${JSON.stringify(got)} expected=${want}`);
}

function pick(files, suffix, version) {
  const found = files.filter((f) => f.endsWith(suffix));
  if (found.length !== 1) throw new Error(`files *${suffix} count=${found.length} expected=1`);
  const file = found[0];
  if (!file.includes(`_${version}_`)) throw new Error(`file=${file} version mismatch expected=${version}`);
  if (!files.includes(`${file}.sig`)) throw new Error(`file=${file}.sig missing`);
  return file;
}

export function buildLatest({ repo, tag, dir, notes, pubkey, pubDate = new Date() }) {
  const version = versionOf(tag);
  const pub = parsePubkey(pubkey);
  const files = readdirSync(dir);
  const platforms = {};
  for (const [key, suffix] of TARGETS) {
    const file = pick(files, suffix, version);
    const signature = readFileSync(join(dir, `${file}.sig`), "utf8").trim();
    verifyMinisign(pub, signature, readFileSync(join(dir, file)), file);
    const url = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(file)}`;
    platforms[key] = { signature, url };
  }
  return { version, notes, pub_date: pubDate.toISOString(), platforms };
}

function main() {
  const keys = ["repo", "tag", "dir", "notes", "conf", "out"];
  const { values: a } = parseArgs({ options: Object.fromEntries(keys.map((k) => [k, { type: "string" }])) });
  for (const k of keys) if (!a[k]) throw new Error(`missing --${k}`);
  if (basename(a.out) !== ASSET) throw new Error(`out=${a.out} expected name=${ASSET}`);
  const conf = JSON.parse(readFileSync(a.conf, "utf8"));
  checkEndpoint(conf, a.repo);
  const notes = readFileSync(a.notes, "utf8").trim();
  const latest = buildLatest({ repo: a.repo, tag: a.tag, dir: a.dir, notes, pubkey: conf?.plugins?.updater?.pubkey ?? "" });
  writeFileSync(`${a.out}.tmp`, `${JSON.stringify(latest, null, 2)}\n`);
  renameSync(`${a.out}.tmp`, a.out);
  for (const [key, p] of Object.entries(latest.platforms)) process.stdout.write(`latest.json platform=${key} url=${p.url}\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main();
  } catch (e) {
    process.stderr.write(`latest-json failed: ${e.message}\n`);
    process.exitCode = 1;
  }
}
