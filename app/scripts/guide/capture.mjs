// 가이드 화면 캡처: `npm run guide:shots [-- --lang <언어>]`(app/ 에서, 언어를 빼면 전부) → docs/guide/img/<언어>/<장>.webp + 누를 곳 위치 targets.js.
// 장마다 콘솔 오류·외부 요청·가짜 백엔드가 모르는 명령·앱 ERROR 로그·화면 글자의 키·이메일·개인 경로·크기 초과·누를 곳 어긋남이
// 하나라도 있으면 아무 파일도 쓰지 않고 종료 코드 1.
import { mkdir, readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { ORIGIN, TIMEOUT_MS, cleanup, evaluate, openPage, sleep, startVite, until } from "./cdp.mjs";
import { FIXTURES, LANGS, runStep, shotsFor } from "./shots.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const OUT = join(here, "../../../docs/guide/img");
const W = 1280;
const H = 800;
/** 품질을 고정해 같은 화면이면 같은 바이트가 나온다. */
const QUALITY = 90;
const MAX_SHOT_BYTES = 300_000;
const MAX_TOTAL_BYTES = 20_000_000;

const FIXTURE_ASSETS = new Map(Object.values(JSON.parse(await readFile(join(FIXTURES, "assets.json"), "utf8"))).map((a) => [a.key, a]));

/** 화면 글자(T16.5)에 있으면 안 되는 꼴 — 가짜 키는 끝 4자리만 보이고, `C:\Users\Public` 은 사람 이름이 아니다. 걸린 값은 출력하지 않는다. */
const FORBIDDEN = {
  key: /\bsk-[\w-]{16,}|\bAIza[\w-]{30,}|[\w-]{32,}/,
  email: /[\w.%+-]+@[\w-]+(\.[\w-]+)*\.[A-Za-z]{2,}/,
  path: /\/home\/|\/Users\/|\/root\/|[A-Za-z]:\\Users\\(?!Public\\)|file:\/\/\/|~\//i,
};
const builtinTexts = JSON.parse(await readFile(join(here, "../../src-tauri/resources/templates/builtin.json"), "utf8"))
  .flatMap((t) => t.design.elements.filter((el) => el.kind === "text").flatMap((el) => [el.text, ...el.text.split("\n")]));
/**
 * 한국어 아닌 장의 화면 글자에 있어도 되는 한국어(F16 예외 칸) — 언어 이름 `한국어`(L_LANG_KO), F14·F15 가 한국어 한 벌로 정한 내장 견본 중 템플릿 견본 글.
 * 견본은 전체 글과 줄마다(썸네일 SVG 는 줄을 따로 그림). 이것들을 지우고도 한글이 남으면 촬영 실패(T16.4). 긴 것부터 지워 짧은 견본이 긴 견본 일부를 먼저 지우지 않게.
 * 한글 2자 이상 또는 전체 4자 이상인 글만 — 짧은 견본(예: 단위 글자)이 화면 어디서나 지워져 다른 한글을 놓치지 않게.
 */
const KO_ALLOWED = [JSON.parse(await readFile(join(here, "../../shared/messages.en.json"), "utf8")).L_LANG_KO, ...builtinTexts]
  .filter((s) => (s.match(/\p{Script=Hangul}/gu) ?? []).length >= 2 || [...s].length >= 4)
  .sort((a, b) => b.length - a.length);
const strayHangul = (text) => KO_ALLOWED.reduce((rest, s) => rest.split(s).join(" "), text).match(/.{0,12}\p{Script=Hangul}.{0,12}/u);

/** 그림(`img`·SVG `image`)이 다 받아져 디코드될 때까지 — 늦게 그려진 썸네일이 장마다 다르게 찍히지 않게. 깨진 그림은 decode 가 실패해 촬영 실패. */
const imagesJs = `(async () => {
  const imgs = [...document.querySelectorAll("img, image")];
  if (imgs.some((i) => i instanceof HTMLImageElement && !(i.complete && i.naturalWidth > 0))) return false;
  await Promise.all(imgs.map((i) => i.decode()));
  return true;
})()`;
/** 포커스 요소와 스크롤 자리 — 두 프레임 사이에 같아야 찍는다. */
const viewJs = `JSON.stringify([document.activeElement?.outerHTML.slice(0, 200), scrollX, scrollY,
  ...[...document.querySelectorAll("*")].filter((el) => el.scrollTop || el.scrollLeft).map((el) => [el.tagName, el.scrollTop, el.scrollLeft])])`;
/** 화면 글자: 본문 글, 입력값, 보이는 요소의 대체 글 속성(읽어 주는 글·말풍선), SVG 글. */
const screenTextJs = `[document.body.innerText, ...[...document.querySelectorAll("input, textarea")].map((el) => el.value),
  ...[...document.querySelectorAll("[placeholder], [title], [aria-label], [alt], svg text")].filter((el) => el.checkVisibility())
    .flatMap((el) => [...["placeholder", "title", "aria-label", "alt"].map((a) => el.getAttribute(a)), el instanceof SVGTextElement ? el.textContent : null]),
].filter(Boolean).join(" ")`;

/** 누를 곳 요소의 화면 위치(px)와, 중심점에서 고른 요소가 그 요소(또는 그 안쪽)인지. 요소가 없으면 null. */
const targetJs = (find) => `(() => {
  const el = ${find};
  if (!el) return null;
  const r = el.getBoundingClientRect();
  const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
  return { x: r.x, y: r.y, w: r.width, h: r.height, center: el.contains(hit) };
})()`;

const targetProblem = (box) => {
  if (!box) return "target not found";
  if (box.w <= 0 || box.h <= 0 || box.x < 0 || box.y < 0 || box.x + box.w > W || box.y + box.h > H) return `target outside ${W}x${H}`;
  return box.center ? null : "target center hits another element";
};

const r4 = (v) => Math.round(v * 1e4) / 1e4;
/** 이미지 대비 비율 — 가이드가 어떤 폭으로 줄여 보여도 같은 자리. */
const ratio = ({ x, y, w, h }) => ({ x: r4(x / W), y: r4(y / H), w: r4(w / W), h: r4(h / H) });

const args = process.argv.slice(2);
if (!(args.length === 0 || (args.length === 2 && args[0] === "--lang"))) {
  process.stderr.write("usage: npm run guide:shots [-- --lang <lang>]\n  env CHROME=<chrome path> (default /usr/bin/google-chrome)\n");
  process.exit(2);
}
const langs = args.length ? [args[1]] : LANGS;
if (!LANGS.includes(langs[0])) {
  process.stderr.write(`capture failed: lang=${langs[0]} unsupported (supported: ${LANGS.join(",")})\n`);
  process.exit(1);
}

const frames = "new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))";
let assetsInFlight = 0;
const quiet = async (page) =>
  assetsInFlight === 0 && (await evaluate(page, 'window.__guide.pending === 0 && document.fonts.status === "loaded"'));

/** 명령 응답·자산 내려받기·글꼴이 끝나고 두 프레임 + 300ms 뒤에도 그대로일 때까지 — 결과 뒤에 이어지는 레이아웃·그림까지 찍히게. */
async function settle(page) {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    if (await quiet(page)) {
      await evaluate(page, frames);
      await sleep(300);
      if (await quiet(page)) return;
    }
    await sleep(100);
  }
  throw new Error("timeout: settle");
}

/** 촬영 직전: 자리 잡고 그림이 디코드되고, 포커스·스크롤이 두 프레임 사이에 그대로일 때까지. */
async function steady(page) {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    await settle(page);
    await until(page, imagesJs, "images decoded");
    const before = await evaluate(page, viewJs);
    await evaluate(page, frames);
    if ((await evaluate(page, viewJs)) === before) return;
  }
  throw new Error("timeout: focus or scroll still moving");
}

/** 한 장: 단계를 밟고 자리 잡으면 판정·글자·누를 곳·그림을 같은 순간에 잰다. 파일은 아직 쓰지 않는다. */
async function capture(page, events, lang, { name, shot, steps, target }) {
  events.length = 0;
  await page.send("Page.navigate", { url: `${ORIGIN}/scripts/guide/index.html?shot=${shot}&lang=${lang}` });
  for (const step of steps) await runStep(page, step, settle);
  await steady(page);
  const probe = await evaluate(page, "window.__guide");
  const text = await evaluate(page, screenTextJs);
  const box = target && (await evaluate(page, targetJs(target)));
  const stray = lang !== "ko" && strayHangul(text);
  const { data } = await page.send("Page.captureScreenshot", { format: "webp", quality: QUALITY });
  const bytes = Buffer.from(data, "base64");
  const problems = [
    ...events,
    ...probe.unknown.map((cmd) => `unknown command ${cmd}`),
    ...probe.logs.filter((l) => l.level === "error").map((l) => `app log error ${l.msg}`),
    ...Object.keys(FORBIDDEN).filter((kind) => FORBIDDEN[kind].test(text)).map((kind) => `screen text has ${kind}`),
    ...(stray ? [`screen text has hangul "${stray[0]}"`] : []),
    ...(bytes.length > MAX_SHOT_BYTES ? [`${bytes.length} bytes > ${MAX_SHOT_BYTES}`] : []),
    ...[target && targetProblem(box)].filter(Boolean),
  ];
  if (problems.length) throw new Error(`lang=${lang} shot=${name}: ${problems.join(" | ")}`);
  process.stdout.write(`lang=${lang} shot=${name} bytes=${bytes.length} calls=${probe.calls.length}\n`);
  return { name, bytes, target: target && ratio(box) };
}

/** 언어 폴더를 만들고, 앞 실행이 끊겨 남은 임시 파일을 지운다(아래 `wx` 쓰기가 막히지 않게). */
async function prepare(dir) {
  await mkdir(dir, { recursive: true });
  for (const f of await readdir(dir)) if (f.endsWith(".tmp")) await rm(join(dir, f));
}

/**
 * 그 언어의 그림들과, 예시 장 이름 → 누를 곳 비율을 담은 일반 스크립트(파일로 열어도 `<script src>` 로 읽힘, 화면 글 없음).
 * 임시 파일을 모두 쓴 뒤에 몰아서 바꿔 끼운다 — 쓰기 실패면 기존 그림이 그대로 남는다.
 */
async function save(lang, shots) {
  const dir = join(OUT, lang);
  const targets = Object.fromEntries(shots.filter((s) => s.target).map((s) => [s.name, s.target]));
  const js = `// Generated by app/scripts/guide/capture.mjs (npm run guide:shots). Do not edit.\nwindow.popGuideTargets = Object.assign(window.popGuideTargets || {}, { ${lang}: ${JSON.stringify(targets, null, 2)} });\n`;
  const files = [...shots.map((s) => [`${s.name}.webp`, s.bytes]), ["targets.js", js]].map(([f, data]) => [join(dir, f), data]);
  for (const [file, data] of files) await writeFile(`${file}.tmp`, data, { flag: "wx" });
  for (const [file] of files) await rename(`${file}.tmp`, file);
  process.stdout.write(`lang=${lang} dir=${relative(join(here, "../../.."), dir)} shots=${shots.length} targets=${Object.keys(targets).length}\n`);
}

/** 이 앞부분으로 시작하지 않는 요청은 외부 요청 — 가이드 Vite 서버·가로채는 자산 주소·인라인만. */
const LOCAL_URLS = [`${ORIGIN}/`, "http://popasset.localhost/", "data:", "blob:"];

/** 페이지 세션의 판정 이벤트 → 문제 한 줄씩. */
function watch(page, events) {
  page.on((msg) => {
    const p = msg.params;
    if (msg.method === "Runtime.consoleAPICalled" && (p.type === "error" || p.type === "assert"))
      events.push(`console.${p.type} ${p.args.map((a) => a.value ?? a.description).join(" ")}`);
    else if (msg.method === "Runtime.exceptionThrown") events.push(`exception ${p.exceptionDetails.exception?.description ?? p.exceptionDetails.text}`);
    else if (msg.method === "Log.entryAdded" && p.entry.level === "error") events.push(`log ${p.entry.text} ${p.entry.url ?? ""}`);
    else if (msg.method === "Network.requestWillBeSent" && !LOCAL_URLS.some((prefix) => p.request.url.startsWith(prefix)))
      events.push(`external request ${p.request.url}`);
    else if (msg.method === "Fetch.requestPaused") void serveAsset(page, p, events);
  });
}

const FONTS = join(here, "../../src-tauri/resources/fonts");

/** 자산 주소 경로 → 읽을 파일·형식: 내장 폰트, 또는 어느 영역이든 fixtures/assets.json 의 키(코드로 그린 예시 사진·로고). 그 밖은 null. */
function assetOf(pathname) {
  const font = pathname.match(/^\/builtin-fonts\/([A-Za-z0-9-]+\.otf)$/);
  if (font) return { file: join(FONTS, font[1]), mime: "font/otf" };
  const fixture = FIXTURE_ASSETS.get(pathname.split("/").pop());
  return fixture ? { file: join(FIXTURES, fixture.file), mime: fixture.mime } : null;
}

/** `http://popasset.localhost/<영역>/<키>`(Windows 자산 주소) 가로채기 — 읽기만 해서 돌려주고, 모르는 주소는 404 + 문제 한 줄. */
async function serveAsset(page, { requestId, request }, events) {
  assetsInFlight++;
  const hit = assetOf(new URL(request.url).pathname);
  const body = hit && (await readFile(hit.file).catch(() => null));
  const reply = { requestId, responseCode: 404, responseHeaders: [{ name: "Access-Control-Allow-Origin", value: "*" }] };
  if (body) {
    reply.responseCode = 200;
    reply.responseHeaders.push({ name: "Content-Type", value: hit.mime });
    reply.body = body.toString("base64");
  } else events.push(`missing asset ${request.url}`);
  await page.send("Fetch.fulfillRequest", reply).catch((e) => events.push(`asset reply failed ${e.message}`));
  assetsInFlight--;
}

/** 그 언어 로캘의 Chrome 탭(앞 언어의 Chrome 은 openPage 가 끝냄)과 판정 이벤트 목록. */
async function openLangPage(lang) {
  const page = await openPage(W, H, lang);
  const events = [];
  watch(page, events);
  for (const domain of ["Page", "Runtime", "Log", "Network"]) await page.send(`${domain}.enable`);
  await page.send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  // 자산 주소를 가로챌 수 있는 http 꼴(Windows)로 만들고, 날짜 표시가 PC 시간대에 따라 바뀌지 않게 고정한다.
  await page.send("Emulation.setUserAgentOverride", { userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36" });
  await page.send("Emulation.setTimezoneOverride", { timezoneId: "Asia/Seoul" });
  await page.send("Fetch.enable", { patterns: [{ urlPattern: "http://popasset.localhost/*" }] });
  // 깜빡이는 입력 커서는 찍는 순간에 따라 보였다 안 보였다 해 같은 장이 다르게 찍힌다 — 커서만 숨긴다.
  await page.send("Page.addScriptToEvaluateOnNewDocument", {
    source: `addEventListener("DOMContentLoaded", () => document.head.append(Object.assign(document.createElement("style"), { textContent: "* { caret-color: transparent !important; }" })));`,
  });
  return { page, events };
}

try {
  for (const lang of langs) await prepare(join(OUT, lang));
  await startVite();
  const done = [];
  for (const lang of langs) {
    const { page, events } = await openLangPage(lang);
    const shots = [];
    for (const s of await shotsFor(lang)) shots.push(await capture(page, events, lang, s));
    done.push([lang, shots]);
  }
  const total = done.flatMap(([, shots]) => shots).reduce((sum, s) => sum + s.bytes.length, 0);
  if (total > MAX_TOTAL_BYTES) throw new Error(`total ${total} bytes > ${MAX_TOTAL_BYTES}`);
  for (const [lang, shots] of done) await save(lang, shots);
} catch (e) {
  process.stderr.write(`capture failed: ${e.message}\n`);
  process.exitCode = 1;
} finally {
  await cleanup();
}
