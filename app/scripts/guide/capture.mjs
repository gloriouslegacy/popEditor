// 가이드 화면 캡처: `node scripts/guide/capture.mjs <출력 폴더>` (app/ 에서). 새 패키지 없이 Vite + 헤드리스 Chrome(CDP 직접).
// 장마다 콘솔 오류·외부 요청·가짜 백엔드가 모르는 명령·앱 ERROR 로그가 하나라도 있으면 종료 코드 1.
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const here = fileURLToPath(new URL(".", import.meta.url));
const CHROME = process.env.CHROME ?? "/usr/bin/google-chrome";
const ORIGIN = "http://127.0.0.1:1430";
const W = 1280;
const H = 800;
const TIMEOUT_MS = 15000;

const FIXTURES = join(here, "fixtures");
const FIXTURE_ASSETS = new Map(Object.values(JSON.parse(await readFile(join(FIXTURES, "assets.json"), "utf8"))).map((a) => [a.key, a]));
const ko = JSON.parse(await readFile(join(here, "../../shared/messages.ko.json"), "utf8"));
const t = (key) => {
  if (!(key in ko)) throw new Error(`unknown message key ${key}`);
  return ko[key];
};

const CAFE = "봄 신메뉴 딸기 라떼 포스터";
const EDIT_ASK = "제목을 더 크게, 가격을 아래에";
const PHOTO = "strawberry-latte.svg";
const keyLabel = t("L_AI_KEY_LABEL").replace("{provider}", t("L_CONN_ANTHROPIC"));
const settingsAi = [["click", t("L_SCREEN_SETTINGS")], ["wait", t("L_AI_FREE_TITLE")]];
const openCafe = [["click", t("L_SCREEN_PROJECTS")], ["click", CAFE], ["wait", t("L_LAYERS")]];
const genForm = [["click", t("L_SCREEN_GENERATE")], ["type", t("L_FIELD_PROMPT"), CAFE], ["attach", PHOTO], ["wait", PHOTO]];
const generated = [...genForm, ["click", t("L_GEN_SUBMIT")], ["wait", t("I_RESULT_PICK")]];
const picked = [...generated, ["click", t("L_VARIANT_NAME").replace("{letter}", "A")], ["wait", t("L_LAYERS")]];
// 가짜 수정 결과(fake/jobs.ts cafeEdit)의 가격 이동 요약 줄.
const priceMoved = t("L_EDIT_SUM_MOVE").replace("{name}", t("L_ROLE_PRICE")).replace("{from}", "300,3550").replace("{to}", "300,3720");

/** 장 = 이름 · 가짜 상태(`?shot=`, 빈 값 = 첫 실행, cafe = 예시 뒤, fail = cafe 에서 생성 실패) · 단계([동작, 보이는 글자, 넣을 값]). 마지막 wait 가 화면 준비 표시. */
const SHOTS = [
  { name: "01-home", shot: "", steps: [["wait", t("I_HOME_RECENT_EMPTY")]] },
  { name: "02-settings-ai", shot: "", steps: [["wait", t("I_HOME_RECENT_EMPTY")], ...settingsAi] },
  {
    name: "03-settings-key",
    shot: "cafe",
    steps: [...settingsAi, ["click", t("L_AI_KEY_ADD")], ["wait", keyLabel], ["scroll", keyLabel]],
  },
  { name: "04-settings-general", shot: "cafe", steps: [...settingsAi, ["click", t("L_SETTINGS_GENERAL")], ["wait", t("L_GENERAL_LANGUAGE")]] },
  { name: "05-preset-list", shot: "cafe", steps: [["click", t("L_SCREEN_PRESETS")], ["wait", "SNS 정사각"]] },
  { name: "e1-preset-cafe", shot: "cafe", steps: [["click", t("L_SCREEN_PRESETS")], ["click", t("L_SECTION_BRAND")], ["wait", t("L_COLOR_ADD")]] },
  { name: "e2-attach-photo", shot: "cafe", steps: genForm },
  { name: "e3-candidates", shot: "cafe", steps: generated },
  { name: "e4-pick", shot: "cafe", steps: picked },
  { name: "e5-chat", shot: "cafe", steps: [...picked, ["type", t("L_FIELD_EDIT_MESSAGE"), EDIT_ASK], ["click", t("L_EDIT_SEND")], ["wait", priceMoved]] },
  { name: "06-projects", shot: "cafe", steps: [["click", t("L_SCREEN_PROJECTS")], ["wait", "주말 플리마켓 안내"]] },
  { name: "07-templates", shot: "cafe", steps: [["click", t("L_SCREEN_GENERATE")], ["wait", "카페 메뉴 포스터"], ["scroll", "카페 메뉴 포스터"]] },
  { name: "08-skills", shot: "cafe", steps: [...settingsAi, ["click", t("L_SETTINGS_SKILLS")], ["wait", t("L_SKILL_BUILTIN_ENGLISH_POLISH_TITLE")]] },
  { name: "e6-edit", shot: "cafe", steps: [...openCafe, ["click", "딸기 라떼"], ["wait", t("L_WEIGHT")]] },
  { name: "e7-export", shot: "cafe", steps: [...openCafe, ["click", t("L_SCREEN_EXPORT")], ["wait", t("L_EXPORT_FOLDER")]] },
  { name: "09-error", shot: "fail", steps: [...genForm, ["click", t("L_GEN_SUBMIT")], ["wait", t("L_GEN_FAIL_TITLE")]] },
];

const out = process.argv[2];
if (!out) {
  process.stderr.write("usage: node scripts/guide/capture.mjs <output dir>\n  env CHROME=<chrome path> (default /usr/bin/google-chrome)\n");
  process.exit(2);
}

function launchChrome(profile) {
  const args = [
    "--headless=new",
    "--remote-debugging-port=0",
    `--user-data-dir=${profile}`,
    `--window-size=${W},${H}`,
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-extensions",
    "about:blank",
  ];
  const proc = spawn(CHROME, args, { stdio: ["ignore", "ignore", "pipe"] });
  const ws = new Promise((resolve, reject) => {
    let buf = "";
    const timer = setTimeout(() => reject(new Error("chrome did not start")), TIMEOUT_MS);
    proc.stderr.on("data", (d) => {
      buf += d;
      const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) {
        clearTimeout(timer);
        resolve(m[1]);
      }
    });
    proc.on("exit", (code) => {
      clearTimeout(timer);
      reject(new Error(`chrome exited code=${code}`));
    });
  });
  return { proc, ws };
}

/** CDP 연결 하나(flatten 세션). send 는 응답 result 를, on 은 세션 이벤트를 받는다. */
async function connect(url) {
  const sock = new WebSocket(url);
  await new Promise((resolve, reject) => {
    sock.onopen = resolve;
    sock.onerror = () => reject(new Error("cdp connect failed"));
  });
  let id = 0;
  const pending = new Map();
  const listeners = [];
  sock.onmessage = (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject, method } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(`${method}: ${msg.error.message}`));
      else resolve(msg.result);
    } else if (msg.method) listeners.forEach((fn) => fn(msg));
  };
  const send = (method, params = {}, sessionId) =>
    new Promise((resolve, reject) => {
      pending.set(++id, { resolve, reject, method });
      sock.send(JSON.stringify({ id, method, params, sessionId }));
    });
  return { send, on: (fn) => listeners.push(fn), close: () => sock.close() };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function evaluate(page, expression) {
  const r = await page.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(`evaluate: ${r.exceptionDetails.text}`);
  return r.result.value;
}

/** 보이는 글자로 고른다 — 그 글자를 innerText 로 가진 가장 안쪽 버튼. */
const clickJs = (text) => `(() => {
  const want = ${JSON.stringify(text)};
  const hit = [...document.querySelectorAll("button, [role=button], a")]
    .filter((el) => el.offsetParent !== null && el.innerText.includes(want))
    .sort((a, b) => a.innerText.length - b.innerText.length)[0];
  if (!hit || hit.disabled) return false;
  hit.click();
  return true;
})()`;

/** 그 글자를 가진 가장 안쪽 요소를 화면 가운데로 — 창 아래에 가려진 구획을 찍을 때. */
const scrollJs = (text) => `(() => {
  const want = ${JSON.stringify(text)};
  const hit = [...document.querySelectorAll("body *")]
    .filter((el) => el.offsetParent !== null && el.innerText?.includes(want))
    .sort((a, b) => a.innerText.length - b.innerText.length)[0];
  if (!hit) return false;
  hit.scrollIntoView({ block: "center" });
  return true;
})()`;

/** 라벨 글자로 입력칸을 찾아 포커스 — 글은 그 뒤 Input.insertText 로 사람이 친 것처럼 넣는다(React 입력 이벤트가 난다). */
const focusJs = (label) => `(() => {
  const want = ${JSON.stringify(label)};
  const hit = [...document.querySelectorAll("textarea, input")]
    .find((el) => el.offsetParent !== null && [...(el.labels ?? [])].some((l) => l.innerText.includes(want)));
  if (!hit) return false;
  hit.focus();
  return true;
})()`;

async function until(page, expression, what) {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    if (await evaluate(page, expression)) return;
    await sleep(100);
  }
  throw new Error(`timeout: ${what}`);
}

/** 첨부 칸(파일 선택 대화상자를 거치지 않음)에 fixtures 의 그림 한 장. */
async function attach(page, file) {
  const selector = '[data-testid="fileInput"]';
  await until(page, `document.querySelector(${JSON.stringify(selector)}) !== null`, `attach "${file}"`);
  const { root } = await page.send("DOM.getDocument");
  const { nodeId } = await page.send("DOM.querySelector", { nodeId: root.nodeId, selector });
  await page.send("DOM.setFileInputFiles", { nodeId, files: [join(FIXTURES, file)] });
}

/** 화면이 자리 잡은 뒤(열릴 때 포커스를 옮기는 화면이 있음) 넣고, 그 칸에 들어갔는지 확인한다. */
async function type(page, label, value) {
  await settle(page);
  await until(page, focusJs(label), `type "${label}"`);
  await page.send("Input.insertText", { text: value });
  await until(page, `document.activeElement?.value === ${JSON.stringify(value)}`, `typed "${label}"`);
}

async function runStep(page, [action, text, value]) {
  if (action === "wait") return until(page, `document.body.innerText.includes(${JSON.stringify(text)})`, `wait "${text}"`);
  if (action === "click") return until(page, clickJs(text), `click "${text}"`);
  if (action === "scroll") return until(page, scrollJs(text), `scroll "${text}"`);
  if (action === "type") return type(page, text, value);
  if (action === "attach") return attach(page, text);
  throw new Error(`unknown step ${action}`);
}

let assetsInFlight = 0;
const quiet = async (page) =>
  assetsInFlight === 0 && (await evaluate(page, 'window.__guide.pending === 0 && document.fonts.status === "loaded"'));

/** 명령 응답·자산 내려받기·글꼴이 끝나고 두 프레임 + 300ms 뒤에도 그대로일 때까지 — 결과 뒤에 이어지는 레이아웃·그림까지 찍히게. */
async function settle(page) {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    if (await quiet(page)) {
      await evaluate(page, "new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))");
      await sleep(300);
      if (await quiet(page)) return;
    }
    await sleep(100);
  }
  throw new Error("timeout: settle");
}

async function capture(page, events, { name, shot, steps }) {
  events.length = 0;
  await page.send("Page.navigate", { url: `${ORIGIN}/scripts/guide/index.html?shot=${shot}` });
  for (const step of steps) await runStep(page, step);
  await settle(page);
  const probe = await evaluate(page, "window.__guide");
  const problems = [
    ...events,
    ...probe.unknown.map((cmd) => `unknown command ${cmd}`),
    ...probe.logs.filter((l) => l.level === "error").map((l) => `app log error ${l.msg}`),
  ];
  if (problems.length) throw new Error(`${name}: ${problems.join(" | ")}`);
  const { data } = await page.send("Page.captureScreenshot", { format: "png" });
  const file = join(out, `${name}.png`);
  await writeFile(file, Buffer.from(data, "base64"));
  process.stdout.write(`shot=${name} file=${file} bytes=${Buffer.byteLength(data, "base64")} calls=${probe.calls.length}\n`);
}

/** 페이지 세션의 판정 이벤트 → 문제 한 줄씩. */
function watch(cdp, sessionId, events) {
  cdp.on((msg) => {
    if (msg.sessionId !== sessionId) return;
    const p = msg.params;
    if (msg.method === "Runtime.consoleAPICalled" && (p.type === "error" || p.type === "assert"))
      events.push(`console.${p.type} ${p.args.map((a) => a.value ?? a.description).join(" ")}`);
    else if (msg.method === "Runtime.exceptionThrown") events.push(`exception ${p.exceptionDetails.exception?.description ?? p.exceptionDetails.text}`);
    else if (msg.method === "Log.entryAdded" && p.entry.level === "error") events.push(`log ${p.entry.text} ${p.entry.url ?? ""}`);
    else if (msg.method === "Network.requestWillBeSent" && !/^(http:\/\/127\.0\.0\.1:1430\/|http:\/\/popasset\.localhost\/|data:|blob:)/.test(p.request.url))
      events.push(`external request ${p.request.url}`);
    else if (msg.method === "Fetch.requestPaused") void serveAsset(cdp, sessionId, p, events);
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
async function serveAsset(cdp, sessionId, { requestId, request }, events) {
  assetsInFlight++;
  const hit = assetOf(new URL(request.url).pathname);
  const body = hit && (await readFile(hit.file).catch(() => null));
  const reply = { requestId, responseCode: 404, responseHeaders: [{ name: "Access-Control-Allow-Origin", value: "*" }] };
  if (body) {
    reply.responseCode = 200;
    reply.responseHeaders.push({ name: "Content-Type", value: hit.mime });
    reply.body = body.toString("base64");
  } else events.push(`missing asset ${request.url}`);
  await cdp.send("Fetch.fulfillRequest", reply, sessionId).catch((e) => events.push(`asset reply failed ${e.message}`));
  assetsInFlight--;
}

let profile, server, chrome, cdp, cleaning;

/** Chrome 이 끝난 뒤에 프로필을 지운다(살아 있으면 파일을 다시 써서 폴더가 남는다). 정상·실패·신호 모두 한 번만. */
const cleanup = () =>
  (cleaning ??= (async () => {
    cdp?.close();
    const proc = chrome?.proc;
    if (proc && proc.exitCode === null && proc.signalCode === null) {
      const exited = new Promise((r) => proc.once("exit", r));
      proc.kill();
      await exited;
    }
    await server?.close();
    if (profile) await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  })());

try {
  await mkdir(out, { recursive: true });
  server = await createServer({ configFile: join(here, "vite.config.ts"), root: join(here, "../..") });
  // Vite 의 SIGTERM 처리기는 서버만 닫고 바로 exit 해 Chrome·프로필 정리를 끊는다 — 떼고 같은 정리 함수로 바꾼다.
  process.removeAllListeners("SIGTERM");
  for (const [signal, code] of [["SIGINT", 130], ["SIGTERM", 143]])
    process.on(signal, () => cleanup().finally(() => process.exit(code)));
  await server.listen();
  profile = await mkdtemp(join(tmpdir(), "guide-chrome-"));
  chrome = launchChrome(profile);
  cdp = await connect(await chrome.ws);
  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
  const page = { send: (method, params) => cdp.send(method, params, sessionId) };
  const events = [];
  watch(cdp, sessionId, events);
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
  for (const s of SHOTS) await capture(page, events, s);
} catch (e) {
  process.stderr.write(`capture failed: ${e.message}\n`);
  process.exitCode = 1;
} finally {
  await cleanup();
}
