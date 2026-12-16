// 실사용자 가이드(F16)·공개 첫 화면(F17) 정적 검사: `npm run guide:check [-- --lang <ko|en>] [-- --names <목록 파일>] [-- --dir <가이드 폴더>]`(app/ 에서).
// 첫 화면은 `--dir` 없이 레포 `docs/` 를 볼 때만 검사한다(릴리스는 푼 가이드 zip 만 `--dir` 로 봄).
// 브라우저가 필요한 검사(폭·복사·스크립트 끔·시뮬레이터·zip)는 여기서 하지 않는다. 새 패키지 0 — HTML 은 정규식 태그 훑기로 읽는다.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, extname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const REPO = fileURLToPath(new URL("../../../", import.meta.url));
const DEFAULTS = {
  guideDir: join(REPO, "docs/guide"),
  messagesDir: join(REPO, "app/shared"),
  notesDir: join(REPO, "docs/release-notes"),
  namesFile: join(REPO, "docs/local/guide-names.txt"),
};
const PAGES = { ko: "index.html", en: "en/index.html" };
const SECTIONS = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
const PROMPTS = ["claude", "codex", "agy"];
const EXAMPLE_NOTE = { ko: "실제 AI 결과는 매번 다릅니다", en: "Actual AI results differ every time" };
/** 프롬프트 글에 있어야 하는 구독 계정 로그인 낱말(영어는 대소문자 무시). */
const PROMPT_WORDS = { ko: ["구독", "로그인"], en: ["subscription", "log in"] };
const OS_LINE = /Windows\s*\/\s*Linux/;
const ERROR_CODES = [
  "E_LOGIN", "E_KEY", "E_LIMIT", "E_NETWORK", "E_AI_BUSY",
  "E_BAD_RESPONSE", "E_CLI", "E_FILE_SIZE", "E_FILE_SIZE_KIB", "E_SKILL_TOTAL",
];
/** 릴리스 노트의 가이드 zip 이름과 웹 주소. */
const NOTE_LINES = ["popeditor-guide-", "github.io/popEditor/guide"];
const MAX_IMAGE_BYTES = 300_000;
const MAX_TOTAL_BYTES = 20_000_000;
const IMAGE_EXT = /\.(webp|png|jpe?g|gif|svg)$/i;
const MAGIC = {
  ".webp": (b) => b.toString("latin1", 0, 4) === "RIFF" && b.toString("latin1", 8, 12) === "WEBP",
  ".svg": (b) => b.toString("utf8").includes("<svg"),
};
/** T16.5 금지 꼴 — 키·이메일·경로는 capture.mjs 의 화면 글자 검사와 같은 꼴(이메일은 그림 배율 이름 `@2x.` 제외). 걸린 값은 출력하지 않는다. */
const KEY = /\bsk-[\w-]{16,}|\bAIza[\w-]{30,}/g;
const KEY_RUN = /[\w-]{32,}/g;
const FORBIDDEN = [
  ["이메일", /[\w.%+-]+@(?!\d+x\.)[\w-]+(\.[\w-]+)*\.[A-Za-z]{2,}/g],
  ["개인 경로", /\/home\/|\/Users\/|\/root\/|[A-Za-z]:[\\/]Users[\\/](?!Public\b)/gi],
  // 16진 색(`#F16`)과 키보드 키 이름(`F2 키`·`F2 key`)은 명세 번호가 아니다.
  ["명세 번호", /(?<!#)\b(?!F(?:[1-9]|1[0-2])(?![\d.])(?:\s?키|\skey\b))[FST]\d+(?:\.\d+)?\b/g],
  [
    "설치 명령 꼴",
    /\b(?:npm|pnpm|yarn|pip3?|winget|brew|apt(?:-get)?|snap)\s+(?:install|add)\b|\b(?:curl|wget)\b[^\n|]*\|\s*(?:sudo\s+)?(?:sh|bash)\b|\b(?:irm|iwr)\b[^\n|]*\|\s*iex\b/gi,
  ],
];
/** 32자 이상 덩어리는 값에서만 찾는다 — html 은 태그·속성 이름, css 는 `--` 식별자·속성 이름, js 는 문자열 밖을 가린다(줄 번호 유지). */
const VALUES = {
  ".html": (s) => s.replace(/<[^>]*>/g, (tag) => tag.replace(/(=\s*(?:"[^"]*"|'[^']*'|[^\s"'>]+))|[^\n]/g, (_, v) => v ?? " ")),
  ".css": (s) => s.replace(/--[\w-]+|[\w-]+(?=\s*:)/g, (m) => blank(m)),
  ".js": (s) => s.replace(/("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`)|[^\n]/g, (_, q) => q ?? " "),
};
/** English 첫 화면에 허용되는 한글은 한국어 페이지 링크 글뿐이다(T17.5). */
const HANGUL = /\p{Script=Hangul}/gu;
const KO_LINK = "한국어";
const REF = new Map([["a", "href"], ["link", "href"], ["script", "src"], ["img", "src"]]);
const TAG = /<([a-zA-Z][\w-]*)((?:\s+[^\s=>/]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*\/?>/g;
const ATTR = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
const ENTITY = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };

const rel = (file) => relative(REPO, file) || ".";
const lineAt = (text, index) => text.slice(0, index).split("\n").length;
const blank = (s) => s.replace(/[^\n]/g, " ");
const decode = (s) =>
  s.replace(/&(#x[\da-f]+|#\d+|\w+);/gi, (m, e) =>
    e[0] !== "#" ? (ENTITY[e] ?? m) : String.fromCodePoint(e[1] === "x" || e[1] === "X" ? parseInt(e.slice(2), 16) : Number(e.slice(1))),
  );
const norm = (s) => s.replace(/\s+/g, " ").trim();
const walk = (dir) => readdirSync(dir, { recursive: true }).map((f) => join(dir, f)).filter((f) => statSync(f).isFile());
const texts = (dir) => (existsSync(dir) ? walk(dir).filter((f) => /\.(html|css|js)$/i.test(f)) : []);

/** 주석·script·style 본문을 같은 길이 공백으로 가려 태그 훑기가 그 안의 `<` 에 속지 않게 한다(줄 번호 유지). */
function parsePage(file) {
  const html = readFileSync(file, "utf8")
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/(<(script|style)\b[^>]*>)([\s\S]*?)(<\/\2>)/gi, (_, open, _tag, body, close) => open + blank(body) + close);
  const tags = [...html.matchAll(TAG)].map((m) => ({
    name: m[1].toLowerCase(),
    index: m.index,
    line: lineAt(html, m.index),
    attrs: Object.fromEntries([...m[2].matchAll(ATTR)].map((a) => [a[1].toLowerCase(), a[2] ?? a[3] ?? a[4] ?? ""])),
  }));
  return { file, html, tags, ids: new Set(tags.map((t) => t.attrs.id).filter(Boolean)) };
}

function endOf(page, tag) {
  const re = new RegExp(`<(/?)${tag.name}\\b[^>]*>`, "gi");
  re.lastIndex = tag.index;
  let depth = 0;
  for (let m; (m = re.exec(page.html)); ) {
    depth += m[1] ? -1 : 1;
    if (depth === 0) return m.index + m[0].length;
  }
  return page.html.length;
}
const inside = (page, tag) => {
  const end = endOf(page, tag);
  return page.tags.filter((t) => t.index > tag.index && t.index < end);
};
const textOf = (page, tag) => norm(decode(page.html.slice(tag.index, endOf(page, tag)).replace(/<[^>]*>/g, " ")));
const section = (page, n) => page.tags.find((t) => t.attrs["data-guide-section"] === n);
const isBlock = (t) => "data-guide-section" in t.attrs || "data-guide-step" in t.attrs;
const label = (t) => ("data-guide-section" in t.attrs ? `절 ${t.attrs["data-guide-section"]}` : `예시 단계 ${t.attrs["data-guide-step"]}`);

function checkSections(page, fail) {
  const got = page.tags.filter((t) => "data-guide-section" in t.attrs).map((t) => t.attrs["data-guide-section"]);
  const missing = SECTIONS.filter((n) => !got.includes(n));
  for (const n of missing) fail(page.file, 0, "T16.1", `절 ${n} 없음(data-guide-section="${n}")`);
  if (!missing.length && got.join() !== SECTIONS.join()) fail(page.file, 0, "T16.1", `절 순서 ${got.join(",")} — 1~9 차례로 한 번씩`);
  for (const t of page.tags.filter(isBlock)) {
    if (!inside(page, t).some((c) => c.name === "img")) fail(page.file, t.line, "T16.2", `${label(t)} 에 이미지 없음`);
  }
}

function checkExample(page, lang, fail) {
  const ex = page.tags.find((t) => "data-guide-example" in t.attrs);
  if (!ex) return fail(page.file, 0, "T16.2", "예시(data-guide-example) 없음");
  if (!inside(page, ex).some((t) => "data-guide-step" in t.attrs)) fail(page.file, ex.line, "T16.2", "예시 단계(data-guide-step) 없음");
  if (!textOf(page, ex).includes(EXAMPLE_NOTE[lang])) fail(page.file, ex.line, "T16.8", `예시에 "${EXAMPLE_NOTE[lang]}" 없음`);
}

/** 상대 경로만 받는다(외부 주소는 `a` 의 http(s) 만, 형식만 본다). 폴더 링크는 파일로 열 때 깨지므로 거부. */
function checkRef(page, tag, value, fail, item) {
  const at = (why) => fail(page.file, tag.line, item, why);
  if (value.startsWith("#")) return page.ids.has(value.slice(1)) || at(`없는 위치 링크 ${value}`);
  if (/^[a-z][\w+.-]*:|^\/\//i.test(value)) {
    return (tag.name === "a" && /^https?:\/\//i.test(value) && URL.canParse(value)) || at(`상대 경로가 아님 ${value}`);
  }
  if (!value) return at(`<${tag.name}> 경로 비어 있음`);
  const target = resolve(dirname(page.file), value.split(/[?#]/)[0]);
  if (!existsSync(target)) return at(`없는 파일 ${value}`);
  if (statSync(target).isDirectory()) return at(`폴더 링크 ${value} — index.html 까지 적기`);
  if (tag.name !== "img") return;
  const valid = MAGIC[extname(target).toLowerCase()];
  if (!valid) at(`이미지 형식 아님 ${value}(webp·svg)`);
  else if (!valid(readFileSync(target))) at(`깨진 이미지 ${value}`);
}

function checkRefs(page, fail, item = "T16.2") {
  for (const t of page.tags) {
    const attr = REF.get(t.name);
    if (t.name === "img" && !t.attrs.alt?.trim()) fail(page.file, t.line, item, "img alt 비어 있음");
    if (!attr || (t.name === "a" && "hreflang" in t.attrs)) continue;
    if (attr in t.attrs || t.name === "img") checkRef(page, t, t.attrs[attr] ?? "", fail, item);
  }
}

/** 다른 언어 페이지 링크는 경로만 본다 — `--lang` 으로 한 언어만 쓸 때 상대 페이지가 아직 없어도 된다. */
function checkLangLink(page, lang, guideDir, fail, item = "T16.2") {
  const other = Object.keys(PAGES).find((l) => l !== lang);
  const want = join(guideDir, PAGES[other]);
  const ok = page.tags.some((t) => t.name === "a" && t.attrs.hreflang === other && resolve(dirname(page.file), t.attrs.href ?? "") === want);
  if (!ok) fail(page.file, 0, item, `다른 언어 링크 없음(<a hreflang="${other}" href="${relative(dirname(page.file), want)}">)`);
}

function loadMessages(dir, lang, fail) {
  const file = join(dir, `messages.${lang}.json`);
  if (!existsSync(file)) return fail(file, 0, "T16.8", "문구 파일 없음");
  try {
    return { file, messages: JSON.parse(readFileSync(file, "utf8")) };
  } catch (e) {
    if (!(e instanceof SyntaxError)) throw e;
    fail(file, 0, "T16.8", "JSON 읽기 실패");
  }
}

/** 절 9 에 오류 문구가 자리표시(`{provider}` 등)를 뺀 조각 그대로 모두 있어야 한다. */
function checkErrors(page, lang, dir, fail) {
  const sec = section(page, "9");
  const loaded = loadMessages(dir, lang, fail);
  if (!sec || !loaded) return;
  const text = textOf(page, sec);
  for (const code of ERROR_CODES) {
    const msg = loaded.messages[code];
    if (typeof msg !== "string") fail(loaded.file, 0, "T16.8", `${code} 문구 없음`);
    else if (msg.split(/\{\w+\}/).map(norm).some((part) => part && !text.includes(part))) {
      fail(page.file, sec.line, "T16.8", `절 9 에 ${code} 문구 없음`);
    }
  }
}

function checkPrompts(page, lang, fail) {
  const sec = section(page, "2");
  if (!sec) return;
  const boxes = inside(page, sec).filter((t) => "data-guide-prompt" in t.attrs);
  const got = boxes.map((t) => t.attrs["data-guide-prompt"]);
  if ([...got].sort().join() !== [...PROMPTS].sort().join()) {
    fail(page.file, sec.line, "T16.9", `절 2 프롬프트 상자 ${got.join(",") || "없음"} — claude·codex·agy 하나씩`);
  }
  for (const box of boxes) {
    const name = box.attrs["data-guide-prompt"];
    const at = (why) => fail(page.file, box.line, "T16.9", `${name} 상자에 ${why}`);
    const inner = inside(page, box);
    const prompt = inner.find((t) => "data-guide-prompt-text" in t.attrs);
    if (!inner.some((t) => t.name === "button" && "data-guide-copy" in t.attrs)) at("복사 버튼(button data-guide-copy) 없음");
    if (!prompt) {
      at("프롬프트 글(data-guide-prompt-text) 없음");
      continue;
    }
    const text = textOf(page, prompt);
    if (!OS_LINE.test(text)) at(`"Windows / Linux" 고르기 줄 없음`);
    for (const word of PROMPT_WORDS[lang]) if (!text.toLowerCase().includes(word)) at(`구독 계정 문구("${word}") 없음`);
  }
}

const guideOrder = (p) => p.tags.filter(isBlock).map(label).join(" / ");
const siteOrder = (p) => p.tags.filter((t) => "data-site-section" in t.attrs).map((t) => t.attrs["data-site-section"]).join(",");

function compareLangs([a, b], fail, item = "T16.1", order = guideOrder) {
  const images = (p) => p.tags.filter((t) => t.name === "img").length;
  if (order(a) !== order(b)) fail(b.file, 0, item, `절 순서가 ${rel(a.file)} 와 다름 — ${order(b)} | ${order(a)}`);
  if (images(a) !== images(b)) fail(b.file, 0, item, `이미지 ${images(b)}장 — ${rel(a.file)} 는 ${images(a)}장`);
}

function loadNames(file, note) {
  if (!existsSync(file)) {
    note(`T16.5 외부 앱 이름 검사 건너뜀: ${rel(file)} 없음`);
    return [];
  }
  return readFileSync(file, "utf8")
    .split("\n")
    .map((s, i) => [s.trim(), i + 1])
    .filter(([s]) => s && !s.startsWith("#"))
    .map(([s, n]) => [`외부 앱 이름(목록 ${n}번째 줄)`, new RegExp(`(?<![\\p{L}\\p{N}])${s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\p{L}\\p{N}])`, "giu")]);
}

const hits = (s, re) => [...s.matchAll(re)].map((m) => lineAt(s, m.index));

function scanText(files, names, fail, item) {
  for (const file of files) {
    const text = readFileSync(file, "utf8");
    const keys = [...hits(text, KEY), ...hits(VALUES[extname(file).toLowerCase()](text), KEY_RUN)];
    for (const [kind, lines] of [["키 꼴", keys], ...[...FORBIDDEN, ...names].map(([kind, re]) => [kind, hits(text, re)])]) {
      for (const line of new Set(lines)) fail(file, line, item, kind);
    }
  }
}

/** 첫 화면(F17): 두 언어 절 순서·그림 수, 링크·그림·alt, 다른 언어 링크(T17.1), en 한글 0·T16.5 금지 꼴(T17.5). */
function checkSite(siteDir, names, fail) {
  const pages = [];
  for (const lang of Object.keys(PAGES)) {
    const file = join(siteDir, PAGES[lang]);
    if (!existsSync(file)) {
      fail(file, 0, "T17.1", "파일 없음");
      continue;
    }
    const page = parsePage(file);
    pages.push(page);
    if (!siteOrder(page)) fail(file, 0, "T17.1", "절 표식(data-site-section) 없음");
    checkRefs(page, fail, "T17.1");
    checkLangLink(page, lang, siteDir, fail, "T17.1");
    // 같은 길이 공백으로 바꿔 줄 번호를 지킨다. page.html 은 주석·script·style 본문이 가려진 글이다.
    const text = page.html.replaceAll(KO_LINK, " ".repeat(KO_LINK.length));
    if (lang === "en") for (const line of new Set(hits(text, HANGUL))) fail(file, line, "T17.5", "한글");
  }
  if (pages.length === 2) compareLangs(pages, fail, "T17.1", siteOrder);
  scanText([...pages.map((p) => p.file), ...texts(join(siteDir, "site"))], names, fail, "T17.5");
}

function checkSizes(guideDir, fail) {
  let total = 0;
  for (const file of walk(guideDir).filter((f) => IMAGE_EXT.test(f))) {
    const size = statSync(file).size;
    total += size;
    if (size > MAX_IMAGE_BYTES) fail(file, 0, "T16.6", `이미지 ${size}B > ${MAX_IMAGE_BYTES}B`);
  }
  if (total > MAX_TOTAL_BYTES) fail(guideDir, 0, "T16.6", `이미지 합 ${total}B > ${MAX_TOTAL_BYTES}B`);
}

function checkNotes(dir, fail) {
  const notes = existsSync(dir) ? readdirSync(dir).filter((f) => /^v.*\.md$/.test(f)) : [];
  if (!notes.length) fail(dir, 0, "T16.8", "릴리스 노트(v*.md) 없음");
  for (const f of notes) {
    const text = readFileSync(join(dir, f), "utf8");
    for (const want of NOTE_LINES) if (!text.includes(want)) fail(join(dir, f), 0, "T16.8", `가이드 줄(${want}) 없음`);
  }
}

/** 실패마다 `파일:줄 항목 이유`(파일 단위면 줄 0). notes 는 건너뛴 검사 안내. */
export function check(options = {}) {
  const o = { ...DEFAULTS, ...options };
  const failures = [];
  const notes = [];
  const fail = (file, line, item, why) => {
    failures.push(`${rel(file)}:${line} ${item} ${why}`);
  };
  const pages = [];
  for (const lang of o.lang ? [o.lang] : Object.keys(PAGES)) {
    const file = join(o.guideDir, PAGES[lang]);
    if (!existsSync(file)) {
      fail(file, 0, "T16.1", "파일 없음");
      continue;
    }
    const page = parsePage(file);
    pages.push(page);
    checkSections(page, fail);
    checkExample(page, lang, fail);
    checkRefs(page, fail);
    checkLangLink(page, lang, o.guideDir, fail);
    checkErrors(page, lang, o.messagesDir, fail);
    checkPrompts(page, lang, fail);
  }
  if (o.lang) notes.push(`T16.1 두 언어 비교 건너뜀: --lang ${o.lang}`);
  else if (pages.length === 2) compareLangs(pages, fail);
  const names = loadNames(o.namesFile, (n) => notes.push(n));
  if (existsSync(o.guideDir)) {
    scanText(texts(o.guideDir), names, fail, "T16.5");
    checkSizes(o.guideDir, fail);
  }
  if (o.siteDir) checkSite(o.siteDir, names, fail);
  checkNotes(o.notesDir, fail);
  return { failures, notes };
}

function main(argv) {
  const options = {};
  for (let i = 0; i < argv.length; i += 2) {
    const [flag, value] = argv.slice(i, i + 2);
    if (flag === "--lang" && Object.hasOwn(PAGES, value ?? "")) options.lang = value;
    else if (flag === "--names" && value) options.namesFile = resolve(process.env.INIT_CWD ?? process.cwd(), value);
    else if (flag === "--dir" && value) options.guideDir = resolve(process.env.INIT_CWD ?? process.cwd(), value);
    else {
      process.stderr.write("usage: npm run guide:check [-- --lang <ko|en>] [-- --names <list file>] [-- --dir <guide folder>]\n");
      return 2;
    }
  }
  if (!options.guideDir) options.siteDir = join(REPO, "docs");
  const { failures, notes } = check(options);
  for (const line of [...notes, ...failures]) process.stdout.write(`${line}\n`);
  process.stdout.write(failures.length ? `guide:check 실패 ${failures.length}건\n` : "guide:check 통과\n");
  return failures.length ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    process.exitCode = main(process.argv.slice(2));
  } catch (e) {
    process.stderr.write(`guide:check 오류: ${e.stack}\n`);
    process.exitCode = 1;
  }
}
