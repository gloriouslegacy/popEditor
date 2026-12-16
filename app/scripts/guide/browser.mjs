// 실사용자 가이드(F16 T16.3·T16.7·T16.9·T16.10)·공개 첫 화면(F17 T17.1~T17.4·T17.8) 브라우저 검사: `npm run guide:browser [-- --dir <가이드 폴더>]`(app/ 에서).
// ko·en 페이지를 파일(file://)과 임시 정적 서버(http://127.0.0.1) 두 방식으로 헤드리스 Chrome 에서 열어 본다. 첫 화면은 `--dir` 없이 `docs/` 를 볼 때만. 정적 검사는 check.mjs.
import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { cleanup, evaluate, openPage, sleep, until } from "./cdp.mjs";
import { WIDTHS, siteMode, themeChecks } from "./site.mjs";

const REPO = fileURLToPath(new URL("../../../", import.meta.url));
const PAGES = { ko: "index.html", en: "en/index.html" };
/** 시뮬레이터 표시 위치·마우스 걷기를 보는 폭(T16.10). */
const WALK_WIDTHS = [360, 1280];
const HEIGHT = 800;
/** 판정 영역 24px — 표시 중심에서 상하좌우로 이만큼 떨어진 점도 표시여야 한다. */
const HIT_HALF = 12;
/** 요소 상자의 오른쪽·아래 끝 좌표는 상자 밖으로 친다 — 그쪽 점만 이만큼 안으로 당긴다. */
const EDGE = 0.05;
const TYPES = {
  ".html": "text/html",
  ".css": "text/css",
  ".js": "text/javascript",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};
const near = (a, b) => Math.abs(a - b) <= 1;

/** 검사 폴더(기본 `docs/`)만 내주는 127.0.0.1 임시 서버, 그 밖은 403. 없는 파일은 404(페이지 콘솔 오류로 드러난다). */
async function startServer(root) {
  const server = createServer((req, res) => {
    const reply = (code, body, type) => {
      res.writeHead(code, type ? { "content-type": type } : {});
      res.end(body);
    };
    let path;
    try {
      path = join(root, new URL(req.url, "http://127.0.0.1").pathname);
    } catch {
      return reply(400);
    }
    if (!path.startsWith(root + sep)) return reply(403);
    readFile(path).then(
      (body) => reply(200, body, TYPES[extname(path)] ?? "application/octet-stream"),
      (e) => reply(e.code === "ENOENT" || e.code === "EISDIR" ? 404 : 500),
    );
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return server;
}

const closeServer = (server) =>
  new Promise((r) => {
    server.closeAllConnections();
    server.close(r);
  });

/** 페이지 하나(언어 하나)의 콘솔 오류·외부 요청을 모은다. 방식마다 base 를 바꾸고 비운다. */
function watch(page) {
  const w = { base: "", errors: [], external: [] };
  // http 로 열면 브라우저가 스스로 서버 맨 위 /favicon.ico 를 한 번 청한다(검사 폴더에 없음) — 이 한 건만 예외.
  const favicon = (url) => url === new URL("/favicon.ico", w.base).href;
  page.on(({ method, params }) => {
    if (method === "Runtime.exceptionThrown") w.errors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text);
    if (method === "Runtime.consoleAPICalled" && params.type === "error") w.errors.push(params.args.map((a) => a.value ?? a.description).join(" "));
    if (method === "Log.entryAdded" && params.entry.level === "error" && !favicon(params.entry.url)) {
      w.errors.push(`${params.entry.text} url=${params.entry.url ?? ""}`);
    }
    const url = params.request?.url;
    if (method === "Network.requestWillBeSent" && !url.startsWith(w.base) && !url.startsWith("data:") && !favicon(url)) {
      w.external.push(url);
    }
  });
  return w;
}

async function load(c, url) {
  await c.page.send("Page.navigate", { url });
  await until(c.page, "document.readyState === 'complete' && [...document.images].every((i) => i.complete)", `load ${PAGES[c.lang]}`);
}

async function click(c, { x, y }) {
  for (const type of ["mousePressed", "mouseReleased"]) await c.page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  await sleep(50);
}

async function enter(c) {
  const key = { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 };
  await c.page.send("Input.dispatchKeyEvent", { type: "keyDown", ...key, text: "\r" });
  await c.page.send("Input.dispatchKeyEvent", { type: "keyUp", ...key });
  await sleep(50);
}

const centerOf = (c, selector) =>
  evaluate(c.page, `(() => { const b = document.querySelector(${JSON.stringify(selector)}); b.scrollIntoView({ block: "center", behavior: "instant" });
    const r = b.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);

/**
 * 지금 보이는 단계·표시·그림 위치와 포커스. 표시(없으면 그림)를 화면 가운데로 즉시 옮긴 뒤 잰다.
 * guide.js 의 focus() 는 theme.css 의 부드러운 스크롤을 타 그 남은 프레임이 위치를 밀 수 있어, 두 프레임 뒤 한 번 더 옮긴다.
 */
const state = (c) =>
  evaluate(c.page, `(async () => {
    const box = document.querySelector("[data-guide-sim]");
    const steps = [...box.querySelectorAll("[data-guide-step]")];
    const i = steps.findIndex((s) => !s.hidden);
    const mark = steps[i].querySelector(".guide-mark");
    const img = steps[i].querySelector("img");
    const center = () => (mark || img).scrollIntoView({ block: "center", behavior: "instant" });
    center();
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    center();
    const r = (e) => { const b = e.getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; };
    const key = steps[i].dataset.guideTarget ?? null;
    const t = key ? ((window.popGuideTargets || {})[${JSON.stringify(c.lang)}] || {})[key] ?? null : null;
    return { i, n: steps.length, key, t, count: box.querySelector("[data-guide-count]").textContent,
      img: r(img), mark: mark ? r(mark) : null, focus: !!mark && document.activeElement === mark,
      restartFocus: document.activeElement === box.querySelector("[data-guide-restart]") };
  })()`);

const hitAll = (c, points, what) =>
  evaluate(c.page, `${JSON.stringify(points)}.every(([x, y]) => document.elementFromPoint(x, y)?.matches(${JSON.stringify(what)}))`);

/** 표시 밖이면서 그 단계 그림 위인 점(표시 테두리에서 30px 떨어진 상하좌우 중 처음 맞는 곳). */
async function missPoint(c, s) {
  const { x, y, w, h } = s.mark;
  for (const p of [[x - 30, y + h / 2], [x + w + 30, y + h / 2], [x + w / 2, y - 30], [x + w / 2, y + h + 30]]) {
    if (await hitAll(c, [p], "[data-guide-step]:not([hidden]) img")) return { x: p[0], y: p[1] };
  }
  return null;
}

/** 표시 위치 = 누를 곳 비율(±1px), 판정 영역 ≥24px, 표시 밖 누름은 그대로, 표시 누름은 다음 — 끝에서 처음부터로. */
async function walkMouse(c) {
  for (;;) {
    const s = await state(c);
    if (!s.mark) {
      c.check(s.i === s.n - 1, "T16.10", `표시 없는 단계 ${s.count}(마지막 단계만 표시 없음)`);
      await click(c, await centerOf(c, "[data-guide-restart]"));
      const back = await state(c);
      return c.check(back.i === 0 && back.count === `1 / ${s.n}`, "T16.10", `처음부터 눌렀더니 ${back.count}`);
    }
    if (!s.t) return c.check(false, "T16.10", `누를 곳 위치 없음 ${s.key}`);
    const exp = { x: s.img.x + s.t.x * s.img.w, y: s.img.y + s.t.y * s.img.h, w: s.t.w * s.img.w, h: s.t.h * s.img.h };
    const pos = ["x", "y", "w", "h"].every((k) => near(s.mark[k], exp[k]));
    c.check(pos, "T16.10", `표시 위치 ${s.key} 표시=${JSON.stringify(s.mark)} 비율=${JSON.stringify(exp)}`);
    const cx = s.mark.x + s.mark.w / 2, cy = s.mark.y + s.mark.h / 2;
    const ring = [[cx - HIT_HALF, cy], [cx + HIT_HALF - EDGE, cy], [cx, cy - HIT_HALF], [cx, cy + HIT_HALF - EDGE]];
    c.check(await hitAll(c, ring, ".guide-mark"), "T16.10", `판정 영역 24px 미만 ${s.key}`);
    const miss = await missPoint(c, s);
    if (c.check(miss, "T16.10", `표시 밖 누를 그림 자리 없음 ${s.key}`)) {
      await click(c, miss);
      const after = await state(c);
      c.check(after.i === s.i, "T16.10", `표시 밖을 눌렀는데 넘어감 ${s.key} ${s.count} → ${after.count}`);
    }
    await click(c, { x: cx, y: cy });
    const next = await state(c);
    if (!c.check(next.i === s.i + 1 && next.count === `${s.i + 2} / ${s.n}`, "T16.10", `표시를 눌렀는데 ${s.count} → ${next.count} ${s.key}`)) return;
  }
}

/** 처음부터 → 표시마다 Enter 로 끝까지 → 끝에서 Enter(처음부터 단추)로 1 단계. */
async function walkKeys(c) {
  await evaluate(c.page, `document.querySelector("[data-guide-restart]").click(), true`);
  let s = await state(c);
  while (s.mark) {
    c.check(s.focus, "T16.10", `Enter 걷기: ${s.count} 표시에 포커스 없음`);
    await enter(c);
    const next = await state(c);
    if (!c.check(next.i === s.i + 1, "T16.10", `Enter 걷기: ${s.count} → ${next.count}`)) return;
    s = next;
  }
  c.check(s.i === s.n - 1 && s.restartFocus, "T16.10", `Enter 걷기: 끝 ${s.count} 처음부터 단추 포커스=${s.restartFocus}`);
  await enter(c);
  const back = await state(c);
  c.check(back.i === 0 && back.count === `1 / ${s.n}` && back.focus, "T16.10", `Enter 걷기: 끝에서 Enter → ${back.count}`);
}

const gesture = (c, expression) =>
  c.page.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true }).then((r) => r.result.value);

/** 복사 단추마다 클립보드를 비우고 눌러 클립보드 글 = 상자 글(T16.9). */
async function copyAll(c) {
  const n = await evaluate(c.page, `document.querySelectorAll("[data-guide-prompt]").length`);
  for (let i = 0; i < n; i++) {
    const name = await evaluate(c.page, `document.querySelectorAll("[data-guide-prompt]")[${i}].dataset.guidePrompt`);
    await gesture(c, `navigator.clipboard.writeText("").then(() => "", (e) => e.message)`);
    await click(c, await centerOf(c, `[data-guide-prompt="${name}"] [data-guide-copy]`));
    await sleep(150);
    const r = await gesture(c, `(async () => {
      const want = document.querySelector('[data-guide-prompt="${name}"] [data-guide-prompt-text]').innerText;
      const got = await navigator.clipboard.readText().catch((e) => "ERR " + e.message);
      let at = 0; while (at < want.length && got[at] === want[at]) at++;
      return { same: got === want, got: got.length, want: want.length, at }; })()`);
    c.check(r.same, "T16.9", `복사 ${name}: 클립보드 ${r.got}자 · 상자 ${r.want}자 · 처음 다른 자리 ${r.at}`);
  }
}

/** 스크립트 끈 채 360 에서: 단계 그림 모두·프롬프트 3개 보이고 선택됨, nav·복사 단추 숨음(T16.9·T16.10). */
async function noScript(c, url) {
  await c.page.send("Emulation.setScriptExecutionDisabled", { value: true });
  try {
    await c.size(360);
    await load(c, url);
    const r = await evaluate(c.page, `(() => { const shown = (sel) => [...document.querySelectorAll(sel)].filter((e) => e.offsetHeight > 0);
      const p = document.querySelector("[data-guide-prompt-text]"); const range = document.createRange(); range.selectNodeContents(p);
      getSelection().removeAllRanges(); getSelection().addRange(range);
      return { steps: document.querySelectorAll("[data-guide-step]").length, imgs: shown("[data-guide-step] img").filter((i) => i.naturalWidth > 0).length,
        prompts: shown("[data-guide-prompt-text]").length, nav: shown("[data-guide-sim-nav]").length, copy: shown("[data-guide-copy]").length,
        select: getSelection().toString() === p.innerText && getComputedStyle(p).userSelect !== "none" }; })()`);
    c.check(r.imgs === r.steps, "T16.10", `스크립트 끔: 단계 그림 ${r.imgs}/${r.steps}장 보임`);
    c.check(r.prompts === 3 && r.select, "T16.9", `스크립트 끔: 프롬프트 ${r.prompts}/3개 보임 · 선택됨=${r.select}`);
    c.check(r.nav === 0 && r.copy === 0, "T16.9", `스크립트 끔: 숨어야 할 것이 보임 nav=${r.nav} 복사 단추=${r.copy}`);
  } finally {
    await c.page.send("Emulation.setScriptExecutionDisabled", { value: false });
  }
}

/** 한 언어·한 방식: 폭마다 넘침(T16.3·T17.2)·시뮬레이터, 그다음 디자인(T17.3·T17.8)·Enter 걷기·복사·스크립트 끔. */
async function runMode(c, url) {
  for (const width of WIDTHS) {
    await c.size(width);
    await load(c, url);
    const o = await evaluate(c.page, `({ sw: document.documentElement.scrollWidth, iw: innerWidth })`);
    c.check(o.sw <= o.iw, "T16.3", `문서 가로 넘침 scrollWidth=${o.sw} innerWidth=${o.iw}`);
    if (WALK_WIDTHS.includes(width)) await walkMouse(c);
  }
  await themeChecks(c, url);
  c.width = "-";
  await walkKeys(c);
  await copyAll(c);
  await noScript(c, url);
}

/**
 * 대상(가이드·첫 화면)의 언어마다 그 로캘 Chrome 하나로 file → http 차례. 실패마다 `대상언어 방식 폭 항목 이유` 한 줄
 * (가이드는 `ko`, 첫 화면은 `site:ko`).
 */
async function runLang({ who, dir, bases: [fileBase, httpBase], run, items }, lang, out) {
  if (!existsSync(join(dir, PAGES[lang]))) return out.fail(`${who}${lang} - - ${items.missing} 파일 없음 ${PAGES[lang]}`);
  const page = await openPage(WIDTHS.at(-1), HEIGHT, lang);
  const w = watch(page);
  for (const d of ["Runtime", "Log", "Network", "Page"]) await page.send(`${d}.enable`);
  // origin 을 주지 않아야 file:// 페이지에도 클립보드 권한이 간다.
  await page.send("Browser.grantPermissions", { permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"] });
  for (const [mode, base] of [["file", fileBase], ["http", httpBase]]) {
    Object.assign(w, { base, errors: [], external: [] });
    const c = { page, lang, width: "-" };
    c.size = (width) => {
      c.width = width;
      return page.send("Emulation.setDeviceMetricsOverride", { width, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
    };
    c.check = (ok, item, why) => {
      out.checks++;
      if (!ok) out.fail(`${who}${lang} ${mode} ${c.width} ${item} ${why}`);
      return ok;
    };
    try {
      await run(c, `${base}${PAGES[lang]}`);
    } catch (e) {
      out.fail(`${who}${lang} ${mode} ${c.width} 실행 ${e.message}`);
    }
    c.width = "-";
    c.check(!w.errors.length, items.errors, `콘솔 오류 ${w.errors.length}건: ${w.errors.join(" | ")}`);
    c.check(!w.external.length, items.external, `외부 요청 ${w.external.length}건: ${w.external.join(" ")}`);
  }
}

/** 인자 없으면 서버 루트 `docs/`·가이드 `docs/guide`·첫 화면도, `--dir` 이면 그 폴더가 루트이자 가이드(풀린 zip, 첫 화면 없음). */
function parseArgs(argv) {
  if (!argv.length) return { root: join(REPO, "docs"), guide: "guide/" };
  if (argv.length === 2 && argv[0] === "--dir" && argv[1]) return { root: resolve(process.env.INIT_CWD ?? process.cwd(), argv[1]), guide: "" };
  return null;
}

async function main(argv) {
  const args = parseArgs(argv);
  if (!args) {
    process.stderr.write("usage: npm run guide:browser [-- --dir <guide folder>]\n");
    return 2;
  }
  const server = await startServer(args.root);
  const roots = [pathToFileURL(args.root + sep).href, `http://127.0.0.1:${server.address().port}/`];
  const targets = [
    {
      who: "",
      dir: join(args.root, args.guide),
      bases: roots.map((r) => r + args.guide),
      run: runMode,
      items: { missing: "T16.1", errors: "T16.10", external: "T16.7" },
    },
  ];
  if (args.guide) targets.push({ who: "site:", dir: args.root, bases: roots, run: siteMode, items: { missing: "T17.1", errors: "T17.3", external: "T17.3" } });
  const out = { checks: 0, failures: [] };
  // 콘솔 오류의 주소·스택에 든 검사 폴더 절대 경로를 빼 폴더 기준 상대 이름만 남긴다(T16.5 개인 경로).
  out.fail = (line) => out.failures.push([...roots, args.root + sep].reduce((s, b) => s.replaceAll(b, ""), line));
  try {
    for (const target of targets) for (const lang of Object.keys(PAGES)) await runLang(target, lang, out);
  } finally {
    await cleanup();
    await closeServer(server);
  }
  for (const line of out.failures) process.stdout.write(`${line}\n`);
  const n = out.failures.length;
  process.stdout.write(n ? `guide:browser 실패 ${n}건(검사 ${out.checks}건)\n` : `guide:browser 통과(검사 ${out.checks}건)\n`);
  return n ? 1 : 0;
}

try {
  process.exitCode = await main(process.argv.slice(2));
} catch (e) {
  process.stderr.write(`guide:browser 오류: ${e.message}\n`);
  process.exitCode = 1;
}
