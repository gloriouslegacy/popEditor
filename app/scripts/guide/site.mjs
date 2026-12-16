// 공개 첫 화면(F17) 브라우저 판정과, 첫 화면·가이드가 함께 받는 디자인 판정(글꼴·다크·동작 줄이기). browser.mjs 가 부른다.
import { evaluate, until } from "./cdp.mjs";

export const WIDTHS = [360, 768, 1280];
/** 방문자 OS 판별(T17.4): [이름, UA, 주 버튼이어야 할 data-os(없으면 "")]. */
const UAS = [
  ["Windows", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36", "windows"],
  ["Linux", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36", "linux"],
  ["Android", "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36", ""],
  ["Mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36", ""],
];

const open = async (c, url) => {
  await c.page.send("Page.navigate", { url });
  await until(c.page, "document.readyState === 'complete'", `load ${c.lang}`);
};

/** 한 화면씩 끝까지 내려 지연 로드 그림을 깨운 뒤 맨 위로 — 그림이 모두 끝날 때까지 기다린다(스크립트 켬일 때만). */
async function load(c, url) {
  await open(c, url);
  await evaluate(c.page, `(async () => {
    const frame = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    for (let y = 0; y < document.documentElement.scrollHeight; y += innerHeight) { scrollTo({ top: y, behavior: "instant" }); await frame(); }
    scrollTo({ top: 0, behavior: "instant" });
    return true; })()`);
  await until(c.page, "[...document.images].every((i) => i.complete)", `images ${c.lang}`);
}

/** 글꼴 Pretendard 읽힘(T17.3), 다크 에뮬레이션에서 본문 배경색이 다름, 동작 줄이기에서 끝까지 내려도 실행 중 애니메이션·전환 0(T17.8). */
export async function themeChecks(c, url) {
  await load(c, url);
  const fonts = await evaluate(c.page, `document.fonts.ready.then(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replaceAll('"', "")))`);
  c.check(fonts.includes("Pretendard"), "T17.3", `Pretendard 글꼴 안 읽힘(읽힌 글꼴 ${fonts.join(",") || "없음"})`);
  const media = (features) => c.page.send("Emulation.setEmulatedMedia", { features });
  try {
    const bg = [];
    for (const value of ["light", "dark"]) {
      await media([{ name: "prefers-color-scheme", value }]);
      bg.push(await evaluate(c.page, "getComputedStyle(document.body).backgroundColor"));
    }
    c.check(bg[0] !== bg[1], "T17.8", `다크에서 본문 배경색이 라이트와 같음 ${bg[0]}`);
    await media([{ name: "prefers-reduced-motion", value: "reduce" }]);
    await load(c, url);
    const n = await evaluate(c.page, `document.getAnimations().filter((a) => a.playState === "running").length`);
    c.check(n === 0, "T17.8", `동작 줄이기에서 실행 중 애니메이션·전환 ${n}개`);
  } finally {
    await media([]);
  }
}

/** UA 마다 `.btn.primary[data-os]` 가 그 OS 하나뿐(Android·Mac 은 없음, T17.4). */
async function osButtons(c, url) {
  const original = await evaluate(c.page, "navigator.userAgent");
  try {
    for (const [name, userAgent, want] of UAS) {
      await c.page.send("Emulation.setUserAgentOverride", { userAgent });
      await load(c, url);
      const got = await evaluate(c.page, `[...new Set([...document.querySelectorAll(".btn.primary[data-os]")].map((a) => a.dataset.os))].join()`);
      c.check(got === want, "T17.4", `UA ${name}: 주 버튼 '${got}' — '${want}' 이어야 함`);
    }
  } finally {
    await c.page.send("Emulation.setUserAgentOverride", { userAgent: original });
  }
}

/** 스크립트 끈 채 360 에서 `[data-os]` 내려받기 버튼 모두 보이고 주 버튼 없음(T17.4). */
async function noScript(c, url) {
  await c.page.send("Emulation.setScriptExecutionDisabled", { value: true });
  try {
    await c.size(360);
    await open(c, url);
    const r = await evaluate(c.page, `(() => { const os = [...document.querySelectorAll("[data-os]")];
      return { n: os.length, shown: os.filter((a) => a.offsetHeight > 0 && getComputedStyle(a).visibility === "visible").length,
        primary: document.querySelectorAll(".btn.primary[data-os]").length }; })()`);
    c.check(r.n >= 2 && r.shown === r.n && !r.primary, "T17.4", `스크립트 끔: 내려받기 버튼 ${r.shown}/${r.n}개 보임 · 주 버튼 ${r.primary}개`);
  } finally {
    await c.page.send("Emulation.setScriptExecutionDisabled", { value: false });
  }
}

/** 첫 화면 한 언어·한 방식: 폭마다 가로 넘침(T17.2)·그림 읽힘(T17.1), 그다음 디자인·OS 버튼·스크립트 끔. */
export async function siteMode(c, url) {
  for (const width of WIDTHS) {
    await c.size(width);
    await load(c, url);
    const o = await evaluate(c.page, `({ sw: document.documentElement.scrollWidth, iw: innerWidth,
      broken: [...document.images].filter((i) => !i.naturalWidth).map((i) => i.getAttribute("src")) })`);
    c.check(o.sw <= o.iw, "T17.2", `문서 가로 넘침 scrollWidth=${o.sw} innerWidth=${o.iw}`);
    c.check(!o.broken.length, "T17.1", `안 읽힌 그림 ${o.broken.join(" ")}`);
  }
  await themeChecks(c, url);
  await osButtons(c, url);
  await noScript(c, url);
}
