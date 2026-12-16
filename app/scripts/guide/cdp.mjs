// 가이드 전용 Vite 서버·헤드리스 Chrome(CDP 직접, 새 패키지 없음) 띄우기와 정리. 캡처와 브라우저 검사가 같이 쓴다.
import { spawn } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const here = fileURLToPath(new URL(".", import.meta.url));
const CHROME = process.env.CHROME ?? "/usr/bin/google-chrome";
/** vite.config.ts 의 host·port 와 같은 값. */
export const ORIGIN = "http://127.0.0.1:1430";
export const TIMEOUT_MS = 15000;

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** 언어 → Chrome 로캘. 파일 선택 단추처럼 브라우저가 그리는 글이 PC 로캘이 아니라 찍는 언어를 따르게. */
const LOCALES = { ko: "ko_KR.UTF-8", en: "en_US.UTF-8" };

function launchChrome(profile, width, height, lang) {
  const locale = LOCALES[lang];
  if (!locale) throw new Error(`chrome locale for lang=${lang} unknown`);
  const args = [
    `--lang=${lang}`,
    "--headless=new",
    "--remote-debugging-port=0",
    `--user-data-dir=${profile}`,
    `--window-size=${width},${height}`,
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    // 바뀐 칸만 다시 그리면 그 경계의 안티에일리어싱이 그린 순서에 따라 달라져 같은 화면이 다른 바이트로 찍힌다.
    "--disable-partial-raster",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-extensions",
    "about:blank",
  ];
  const env = { ...process.env, LANGUAGE: lang, LANG: locale, LC_ALL: locale };
  const proc = spawn(CHROME, args, { stdio: ["ignore", "ignore", "pipe"], env });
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

export async function evaluate(page, expression) {
  const r = await page.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(`evaluate: ${r.exceptionDetails.text}`);
  return r.result.value;
}

export async function until(page, expression, what) {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    if (await evaluate(page, expression)) return;
    await sleep(100);
  }
  throw new Error(`timeout: ${what}`);
}

let profile, server, chrome, cdp, cleaning;

const KILL_AFTER_MS = 5000;

/** 띄운 Chrome 을 끝낸 뒤에 프로필을 지운다(살아 있으면 파일을 다시 써서 폴더가 남는다). SIGTERM 에 안 끝나면 SIGKILL. */
async function closeChrome() {
  cdp?.close();
  const proc = chrome?.proc;
  if (proc && proc.exitCode === null && proc.signalCode === null) {
    const exited = new Promise((r) => proc.once("exit", r));
    proc.kill();
    const force = setTimeout(() => proc.kill("SIGKILL"), KILL_AFTER_MS);
    await exited;
    clearTimeout(force);
  }
  if (profile) await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  [cdp, chrome, profile] = [];
}

/** Chrome·프로필·서버 정리. 정상·실패·신호 모두 한 번만. */
export const cleanup = () =>
  (cleaning ??= (async () => {
    await closeChrome();
    await server?.close();
  })());

/** Vite 의 신호 처리기는 서버만 닫고 바로 exit 해 Chrome·프로필 정리를 끊는다 — 떼고 같은 정리 함수로 바꾼다. */
function guardSignals() {
  for (const [signal, code] of [["SIGINT", 130], ["SIGTERM", 143]]) {
    process.removeAllListeners(signal);
    process.on(signal, () => cleanup().finally(() => process.exit(code)));
  }
}

/** 앱 화면 코드를 가짜 ipc 로 띄우는 가이드 Vite 서버(ORIGIN). */
export async function startVite() {
  server = await createServer({ configFile: join(here, "vite.config.ts"), root: join(here, "../..") });
  guardSignals();
  await server.listen();
}

/**
 * `lang`(LOCALES 의 키) 로캘의 Chrome 을 띄우고 빈 탭 하나에 붙는다 — 앞서 띄운 Chrome 은 먼저 끝내고 지운다(언어마다 다시 부름).
 * send 는 그 탭에 보내고, on 은 그 탭의 이벤트만 받는다. 끝나면 cleanup().
 */
export async function openPage(width, height, lang) {
  guardSignals();
  await closeChrome();
  profile = await mkdtemp(join(tmpdir(), "guide-chrome-"));
  chrome = launchChrome(profile, width, height, lang);
  const conn = (cdp = await connect(await chrome.ws));
  const { targetId } = await conn.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await conn.send("Target.attachToTarget", { targetId, flatten: true });
  return {
    send: (method, params) => conn.send(method, params, sessionId),
    on: (fn) => conn.on((msg) => msg.sessionId === sessionId && fn(msg)),
  };
}
