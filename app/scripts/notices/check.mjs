// 고지 파일 머리 줄의 lock 지문이 지금 lock 과 같은지 검사(F27 T27.3, 구조안 s9 §4-3). cargo·node_modules 없이 돈다.
// 실행: app/ 에서 `npm run notices:check`. 인자로 app 폴더를 주면 그 폴더 기준(시험의 임시 사본용).
// 출력에 절대 경로를 남기지 않는다 — app 기준 상대 이름만.
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { lockFingerprint } from "./rules.mjs";

const APP = resolve(process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), "..", ".."));
const NOTICES = "src-tauri/resources/notices/THIRD-PARTY-NOTICES.txt";

function read(name) {
  try {
    return readFileSync(join(APP, name), "utf8");
  } catch (cause) {
    throw new Error(`cannot read ${name}`, { cause });
  }
}

try {
  const expected = lockFingerprint(read("package-lock.json"), read("src-tauri/Cargo.lock"));
  const found = read(NOTICES).split(/\r?\n/, 1)[0];
  if (found === expected) {
    process.stdout.write(`notices:check ok ${expected}\n`);
  } else {
    process.stderr.write(`notices:check failed: ${NOTICES} does not match the lock files — run npm run notices\n`);
    process.stderr.write(`  notices: ${found}\n  locks:   ${expected}\n`);
    process.exitCode = 1;
  }
} catch (err) {
  const code = err.cause?.code ? ` (${err.cause.code})` : "";
  process.stderr.write(`notices:check failed: ${err.message}${code}\n`);
  process.exitCode = 1;
}
