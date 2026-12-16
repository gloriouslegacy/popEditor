// 실행: node --test scripts/guide/check.test.mjs (app/ 에서, node 내장 시험 — 새 패키지 0)
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { check } from "./check.mjs";

const SAMPLE = fileURLToPath(new URL("./samples/pass", import.meta.url));
const SCRIPT = fileURLToPath(new URL("./check.mjs", import.meta.url));
const KO = "guide/index.html";
const EN = "guide/en/index.html";
const NOTE = "notes/v0.1.0.md";
const KO_IMG = '<img src="img/ko/shot.svg" alt="화면 4">';
const EN_IMG = '<img src="../img/en/shot.svg" alt="Screen 4">';
const STEP_KO = '<img src="img/ko/shot.svg" alt="예시 2">';
const STEP_EN = '<img src="../img/en/shot.svg" alt="Example 2">';
const OS = "내 컴퓨터: Windows / Linux";
const COPY = '<button type="button" data-guide-copy>복사</button>';
const AGY = '<div data-guide-prompt="agy">';
// 금지 꼴은 레포 안 다른 검사기에 걸리지 않게 실행 중에 조립한다.
const FAKE_KEY = ["sk", "test", "x".repeat(20)].join("-");
const FAKE_MAIL = ["someone", "mail.example"].join("@");
const RUN = "a1".repeat(16);
const WEB = "https://example.github.io/popEditor/guide/";
const SITE_KO = "index.html";
const SITE_EN = "en/index.html";
const SITE_IMG = '<img src="guide/img/ko/shot.svg" alt="앱 화면">';
const SITE_GUIDE = '<a href="guide/index.html">가이드</a>';
/** 통과하는 첫 화면 한 쌍(언어 링크·절 표식·그림·가이드 링크·외부 링크·스크립트). */
const SITE = [
  [SITE_KO, null, `<html lang="ko"><a hreflang="en" href="en/index.html">English</a>
<section data-site-section="1" id="top"><h1>시안 만들기</h1>${SITE_IMG}${SITE_GUIDE}</section>
<section data-site-section="2"><a href="https://github.com/example/app/releases/latest" data-os="windows">Windows</a><a href="#top">위로</a></section>
<script src="site/site.js"></script></html>\n`],
  [SITE_EN, null, `<html lang="en"><a hreflang="ko" href="../index.html">한국어</a>
<section data-site-section="1" id="top"><h1>Make drafts</h1><img src="../guide/img/en/shot.svg" alt="App screen"><a href="../guide/en/index.html">Guide</a></section>
<section data-site-section="2"><a href="https://github.com/example/app/releases/latest" data-os="windows">Windows</a><a href="#top">Top</a></section>
<script src="../site/site.js"></script></html>\n`],
  ["site/site.js", null, "document.documentElement.dataset.ready = \"1\";\n"],
];

/** 통과 표본을 임시 폴더로 복사하고 [파일, 찾을 글, 바꿀 글] 을 적용한다(찾을 글 null 이면 파일 전체를 씀). */
function sample(t, edits = []) {
  const dir = mkdtempSync(join(tmpdir(), "guide-check-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  cpSync(SAMPLE, dir, { recursive: true });
  mkdirSync(join(dir, "notes"));
  writeFileSync(join(dir, NOTE), `# v0.1.0\n\n가이드: \`popeditor-guide-0.1.0.zip\` · ${WEB}\n`);
  for (const [file, from, to] of edits) {
    const path = join(dir, file);
    if (from === null) {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, to);
      continue;
    }
    const text = readFileSync(path, "utf8");
    assert.ok(text.includes(from), `표본에 없는 글: ${file} ${from}`);
    writeFileSync(path, text.replace(from, to));
  }
  return dir;
}

const run = (dir, extra = {}) =>
  check({
    guideDir: join(dir, "guide"),
    messagesDir: join(dir, "shared"),
    notesDir: join(dir, "notes"),
    namesFile: join(dir, "names.txt"),
    ...extra,
  });

/** 실패가 1건 이상이고 모두 그 항목이어야 한다. */
function onlyFails(failures, item) {
  assert.ok(failures.length > 0, "실패가 나와야 함");
  for (const line of failures) assert.match(line, new RegExp(`^\\S+:\\d+ ${item.replace(".", "\\.")} `), line);
}

test("통과 표본은 실패 0", (t) => {
  const { failures, notes } = run(sample(t));
  assert.deepEqual(failures, []);
  assert.deepEqual(notes, []);
});

const BROKEN = [
  ["T16.1", "절 하나 빠짐", [[KO, 'data-guide-section="3"', 'data-guide-section="x"']]],
  ["T16.1", "en 절 순서 바뀜", [[EN, 'data-guide-section="5"', 'data-guide-section="6"'], [EN, '"6"><h2>Edit directly', '"5"><h2>Edit directly']]],
  ["T16.1", "en 이미지 수 다름", [[EN, EN_IMG, EN_IMG + EN_IMG]]],
  ["T16.2", "절에 이미지 없음", [[KO, KO_IMG, ""], [EN, EN_IMG, ""]]],
  ["T16.2", "예시 단계에 이미지 없음", [[KO, STEP_KO, ""], [EN, STEP_EN, ""]]],
  ["T16.2", "alt 비어 있음", [[KO, 'alt="화면 4"', 'alt=" "']]],
  ["T16.2", "없는 이미지 파일", [[KO, KO_IMG, '<img src="img/ko/none.svg" alt="화면 4">']]],
  ["T16.2", "깨진 이미지", [["guide/img/en/shot.svg", null, "not an image"]]],
  ["T16.2", "이미지 형식 아님", [["guide/img/ko/shot.png", null, "x"], [KO, KO_IMG, '<img src="img/ko/shot.png" alt="화면 4">']]],
  ["T16.2", "외부 주소 이미지", [[KO, KO_IMG, '<img src="https://example.com/a.webp" alt="화면 4">']]],
  ["T16.2", "외부 스크립트", [[EN, '<script src="../guide.js">', '<script src="//example.com/x.js">']]],
  ["T16.2", "폴더 링크", [[KO, 'href="#install"', 'href="en/"']]],
  ["T16.2", "없는 위치 링크", [[EN, 'href="#install"', 'href="#nope"']]],
  ["T16.2", "다른 언어 링크 없음", [[EN, 'hreflang="ko"', 'lang="ko"']]],
  ["T16.2", "다른 언어 링크가 폴더", [[KO, 'hreflang="en" href="en/index.html"', 'hreflang="en" href="en/"']]],
  ["T16.2", "예시 없음", [[KO, "data-guide-example", "data-x"], [EN, "data-guide-example", "data-x"]]],
  ["T16.5", "js 에 키 꼴", [["guide/guide.js", null, `const k = "${FAKE_KEY}";\n`]]],
  ["T16.5", "css 에 이메일", [["guide/guide.css", null, `/* ${FAKE_MAIL} */\n`]]],
  ["T16.5", "html 본문 글에 32자 덩어리", [[EN, "Edit directly</h2>", `Edit directly ${RUN}</h2>`]]],
  ["T16.5", "html 속성값에 32자 덩어리", [[KO, 'alt="화면 4"', `alt="화면 4" title="${RUN}"`]]],
  ["T16.5", "js 문자열에 32자 덩어리", [["guide/guide.js", null, `const v = '${RUN}';\n`]]],
  ["T16.5", "css 값에 32자 덩어리", [["guide/guide.css", null, `body::after { content: "${RUN}"; }\n`]]],
  ["T16.5", "F13 키는 키 이름이 아님", [[KO, "<h2>출력</h2>", "<h2>출력 F13 키</h2>"]]],
  ["T16.5", "html 에 개인 경로", [[KO, "C:\\Users\\Public", "C:\\Users\\kim\\Desktop"]]],
  ["T16.5", "html 에 home 경로", [[EN, "in the app settings", "in /home/kim/app"]]],
  ["T16.5", "명세 번호", [[EN, "Troubleshooting</h2>", "Troubleshooting T16.9</h2>"]]],
  ["T16.5", "프롬프트에 npm install", [[KO, OS, `${OS} npm install -g claude`]]],
  ["T16.5", "curl | sh", [[EN, "Not an API key login.", "curl -fsSL example.com/i | sh"]]],
  ["T16.5", "irm | iex", [[EN, "Not an API key login.", "irm example.com/i.ps1 | iex"]]],
  ["T16.5", "외부 앱 이름", [[EN, "Edit directly</h2>", "Edit directly like acmedraw</h2>"]]],
  ["T16.6", "이미지 한 장 300KB 넘음", [["guide/img/en/big.svg", null, `<svg>${" ".repeat(300_000)}</svg>`]]],
  ["T16.8", "예시 문구 없음", [[KO, "실제 AI 결과는 매번 다릅니다.", "결과 예시입니다."]]],
  ["T16.8", "절 9 오류 문구 빠짐", [[EN, "<li>Claude AI server is busy.</li>", ""]]],
  ["T16.8", "절 9 자리표시 사이 글 다름", [[KO, "20MB 를 넘습니다", "20MB 초과"]]],
  ["T16.8", "문구 파일에 코드 없음", [["shared/messages.en.json", '"E_CLI"', '"E_CLI_OLD"']]],
  ["T16.8", "릴리스 노트에 가이드 줄 없음", [[NOTE, null, "# v0.1.0\n"]]],
  ["T16.8", "릴리스 노트에 웹 주소 없음", [[NOTE, null, "# v0.1.0\n`popeditor-guide-0.1.0.zip`\n"]]],
  ["T16.9", "프롬프트 상자 하나 빠짐", [[KO, AGY, "<div>"]]],
  ["T16.9", "OS 고르기 줄 없음", [[KO, OS, "내 컴퓨터: Windows"]]],
  ["T16.9", "구독 문구 없음", [[EN, "subscription (paid plan)", "work"]]],
  ["T16.9", "복사 버튼 없음", [[KO, COPY, ""]]],
  ["T16.9", "프롬프트 글 표식 없음", [[EN, "<pre data-guide-prompt-text>", "<pre>"]]],
];

for (const [item, name, edits] of BROKEN) {
  test(`${item} ${name} → 그 항목만 실패`, (t) => {
    onlyFails(run(sample(t, edits)).failures, item);
  });
}

test("첫 화면 통과 표본은 실패 0", (t) => {
  const dir = sample(t, SITE);
  assert.deepEqual(run(dir, { siteDir: dir }).failures, []);
});

const BROKEN_SITE = [
  ["T17.1", "첫 화면 en 절 순서 바뀜", [[SITE_EN, 'data-site-section="1"', 'data-site-section="3"']]],
  ["T17.1", "첫 화면 en 그림 수 다름", [[SITE_EN, 'alt="App screen">', 'alt="App screen"><img src="../guide/img/en/shot.svg" alt="App">']]],
  ["T17.1", "첫 화면 절 표식 없음", [[SITE_KO, null, `<a hreflang="en" href="en/index.html">English</a>${SITE_IMG}\n`], [SITE_EN, null, '<a hreflang="ko" href="../index.html">한국어</a><img src="../guide/img/en/shot.svg" alt="App">\n']]],
  ["T17.1", "첫 화면 없는 그림", [[SITE_KO, SITE_IMG, '<img src="guide/img/ko/none.svg" alt="앱 화면">']]],
  ["T17.1", "첫 화면 alt 비어 있음", [[SITE_KO, 'alt="앱 화면"', 'alt=""']]],
  ["T17.1", "첫 화면 깨진 가이드 링크", [[SITE_KO, SITE_GUIDE, '<a href="guide/none.html">가이드</a>']]],
  ["T17.1", "첫 화면 다른 언어 링크 없음", [[SITE_EN, 'hreflang="ko"', 'lang="ko"']]],
  ["T17.1", "첫 화면 en 페이지 없음", [], (dir) => rmSync(join(dir, SITE_EN))],
  ["T17.5", "첫 화면 en 글에 한글", [[SITE_EN, "<h1>Make drafts</h1>", "<h1>Make drafts 시안</h1>"]]],
  ["T17.5", "첫 화면 en 속성에 한글", [[SITE_EN, 'alt="App screen"', 'alt="앱 screen"']]],
  ["T17.5", "첫 화면 명세 번호", [[SITE_KO, "<h1>시안 만들기</h1>", "<h1>시안 만들기 F17</h1>"]]],
  ["T17.5", "첫 화면 스크립트에 키 꼴", [["site/site.js", null, `const k = "${FAKE_KEY}";\n`]]],
];

for (const [item, name, edits, after] of BROKEN_SITE) {
  test(`${item} ${name} → 그 항목만 실패`, (t) => {
    const dir = sample(t, [...SITE, ...edits]);
    after?.(dir);
    onlyFails(run(dir, { siteDir: dir }).failures, item);
  });
}

test("T16.5 오탐 제외: css `--` 식별자·속성 이름, html 속성 이름, js 문자열 밖, 16진 색, 키 이름, 붙은 글자, 그림 배율", (t) => {
  const css = ":root { --guide-simulator-target-highlight-color: #F16; }\n.a { color: #F5F5F5; }\n/* logo@2x.webp shot@3x.png */\n";
  const edits = [
    ["guide/guide.css", null, css],
    ["guide/guide.js", null, "const guideSimulatorTargetHighlightTimer = 1;\n"],
    [KO, "<h2>출력</h2>", "<h2 data-guide-very-long-boolean-attribute-name>출력 F2 키 F12키 XF16</h2>"],
    [EN, "<h2>Export</h2>", "<h2>Export (F2 key)</h2>"],
  ];
  assert.deepEqual(run(sample(t, edits)).failures, []);
});

test("문구 파일이 없으면 그 파일 한 줄, JSON 이 깨지면 `파일:0 T16.8 JSON 읽기 실패` 한 줄", (t) => {
  const dir = sample(t, [["shared/messages.en.json", null, "{ broken"]]);
  rmSync(join(dir, "shared/messages.ko.json"));
  const { failures } = run(dir);
  assert.equal(failures.length, 2, failures.join("\n"));
  assert.match(failures[0], /shared\/messages\.ko\.json:0 T16\.8 문구 파일 없음$/);
  assert.match(failures[1], /shared\/messages\.en\.json:0 T16\.8 JSON 읽기 실패$/);
});

test("T16.6 이미지 합 20MB 넘음 → 그 항목만 실패", (t) => {
  const big = `<svg>${" ".repeat(290_000)}</svg>`;
  const edits = Array.from({ length: 70 }, (_, i) => [`guide/img/ko/fill-${i}.svg`, null, big]);
  const { failures } = run(sample(t, edits));
  onlyFails(failures, "T16.6");
  assert.equal(failures.length, 1);
});

test("webp 는 RIFF·WEBP 머리로 판정", (t) => {
  const webp = Buffer.concat([Buffer.from("RIFF"), Buffer.alloc(4), Buffer.from("WEBPVP8 ")]);
  const dir = sample(t, [[KO, KO_IMG, '<img src="img/ko/a.webp" alt="화면 4">'], [EN, EN_IMG, '<img src="../img/en/a.webp" alt="Screen 4">']]);
  writeFileSync(join(dir, "guide/img/ko/a.webp"), webp);
  writeFileSync(join(dir, "guide/img/en/a.webp"), webp);
  assert.deepEqual(run(dir).failures, []);
  writeFileSync(join(dir, "guide/img/en/a.webp"), Buffer.from("RIFF0000PNG!"));
  onlyFails(run(dir).failures, "T16.2");
});

test("목록 파일이 없으면 외부 앱 이름 검사를 건너뛰고 한 줄 알림", (t) => {
  const dir = sample(t, [[EN, "Edit directly</h2>", "Edit directly like Acmedraw</h2>"]]);
  const { failures, notes } = run(dir, { namesFile: join(dir, "none.txt") });
  assert.deepEqual(failures, []);
  assert.equal(notes.length, 1);
  assert.match(notes[0], /T16\.5 .*none\.txt 없음/);
});

test("걸린 비밀값은 출력하지 않는다", (t) => {
  const { failures } = run(sample(t, [["guide/guide.js", null, `"${FAKE_KEY}" "${FAKE_MAIL}"\n`]]));
  assert.equal(failures.length, 2);
  assert.ok(failures[0].endsWith("guide/guide.js:1 T16.5 키 꼴"), failures[0]);
  assert.ok(failures[1].endsWith("guide/guide.js:1 T16.5 이메일"), failures[1]);
  for (const line of failures) assert.ok(!line.includes(FAKE_KEY) && !line.includes(FAKE_MAIL), line);
});

test("T16.1 en 페이지 없음 → `파일:0 T16.1 파일 없음` 한 줄", (t) => {
  const dir = sample(t);
  rmSync(join(dir, EN));
  const { failures } = run(dir);
  assert.equal(failures.length, 1);
  assert.match(failures[0], /guide\/en\/index\.html:0 T16\.1 파일 없음$/);
});

test("--lang ko 는 en 페이지 없이 통과하고 두 언어 비교를 건너뜀", (t) => {
  const dir = sample(t);
  rmSync(join(dir, EN));
  const { failures, notes } = run(dir, { lang: "ko" });
  assert.deepEqual(failures, []);
  assert.deepEqual(notes, ["T16.1 두 언어 비교 건너뜀: --lang ko"]);
});

test("CLI: 모르는 인자(--zip 포함)는 종료 2", () => {
  for (const args of [["--zip", "a.zip"], ["--lang", "xx"], ["--names"], ["--dir"]]) {
    const r = spawnSync(process.execPath, [SCRIPT, ...args], { encoding: "utf8" });
    assert.equal(r.status, 2, args.join(" "));
    assert.match(r.stderr, /usage/);
  }
});

test("CLI: --dir 은 그 폴더를 검사(풀린 zip) — 빈 폴더면 두 페이지 파일 없음, 종료 1, 첫 화면은 보지 않음", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "guide-check-dir-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const r = spawnSync(process.execPath, [SCRIPT, "--dir", dir, "--names", "no-such-list.txt"], { encoding: "utf8" });
  assert.equal(r.status, 1);
  for (const page of ["index.html", "en/index.html"]) {
    assert.ok(r.stdout.includes(`${basename(dir)}/${page}:0 T16.1 파일 없음`), r.stdout);
  }
  assert.ok(!r.stdout.includes("T17."), r.stdout);
});
test("CLI: 레포 가이드·첫 화면 검사 — 실패면 종료 1, 줄마다 `파일:줄 항목 이유`", () => {
  const r = spawnSync(process.execPath, [SCRIPT, "--names", "no-such-list.txt"], { encoding: "utf8" });
  const lines = r.stdout.trim().split("\n");
  assert.match(lines[0], /^T16\.5 외부 앱 이름 검사 건너뜀: /);
  assert.equal(r.status, lines.at(-1) === "guide:check 통과" ? 0 : 1);
  for (const line of lines.slice(1, -1)) assert.match(line, /^\S+:\d+ T1[67]\.\d+ \S/);
});
