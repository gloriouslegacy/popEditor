// 가이드 캡처 장 목록과 단계 실행. 단계는 두 언어 공용 — 보이는 글자는 문구 키(messages.<lang>.json)와 언어별 가짜 데이터 글자로 찾는다.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { until } from "./cdp.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
export const FIXTURES = join(here, "fixtures");
const PHOTO = "strawberry-latte.svg";

/** 언어별 가짜 데이터 글자(fake/data.<lang>.ts·fixtures 와 같은 값). 여기 있는 언어만 찍을 수 있다. */
const DATA = {
  ko: {
    cafe: "봄 신메뉴 딸기 라떼 포스터",
    editAsk: "제목을 더 크게, 가격을 아래에",
    title: "딸기 라떼",
    squarePreset: "SNS 정사각",
    otherProject: "주말 플리마켓 안내",
    template: "카페 메뉴 포스터",
  },
  en: {
    cafe: "Spring latte poster",
    editAsk: "Make the title bigger, move the price down",
    title: "Strawberry Latte",
    squarePreset: "Social Square",
    otherProject: "Weekend flea market notice",
    template: "Cafe menu poster",
  },
};
export const LANGS = Object.keys(DATA);

/** 그 글자를 innerText 로 가진 가장 안쪽 보이는 버튼(같은 길이면 문서 앞쪽)을 내는 식. `selector` = 글자 대신 다른 조건으로 고를 때(아래 `named`). */
const byText = (text, selector = "button, [role=button], a") => `[...document.querySelectorAll(${JSON.stringify(selector)})]
  .filter((el) => el.offsetParent !== null && el.innerText.includes(${JSON.stringify(text)}))
  .sort((a, b) => a.innerText.length - b.innerText.length)[0]`;

/** 아이콘만 있는 단추(입력 카드의 보내기)를 접근성 이름으로 — click 단계의 [글자, selector] 와 byText 인자 꼴. */
const named = (label) => ["", `button[aria-label=${JSON.stringify(label)}]`];

const clickJs = (text, selector) => `(() => {
  const hit = ${byText(text, selector)};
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

/** 첨부 칸(파일 선택 대화상자를 거치지 않음)에 fixtures 의 그림 한 장. */
async function attach(page, file) {
  const selector = '[data-testid="fileInput"]';
  await until(page, `document.querySelector(${JSON.stringify(selector)}) !== null`, `attach "${file}"`);
  const { root } = await page.send("DOM.getDocument");
  const { nodeId } = await page.send("DOM.querySelector", { nodeId: root.nodeId, selector });
  await page.send("DOM.setFileInputFiles", { nodeId, files: [join(FIXTURES, file)] });
}

/** 화면이 자리 잡은 뒤(열릴 때 포커스를 옮기는 화면이 있음) 넣고, 그 칸에 들어갔는지 확인한다. */
async function type(page, label, value, settle) {
  await settle(page);
  await until(page, focusJs(label), `type "${label}"`);
  await page.send("Input.insertText", { text: value });
  await until(page, `document.activeElement?.value === ${JSON.stringify(value)}`, `typed "${label}"`);
}

/** 단계 하나(click 의 value = byText 의 selector). settle(page) 는 명령 응답·자산·글꼴이 끝날 때까지 기다리는 캡처 쪽 함수. */
export async function runStep(page, [action, text, value], settle) {
  if (action === "wait") return until(page, `document.body.innerText.includes(${JSON.stringify(text)})`, `wait "${text}"`);
  if (action === "click") return until(page, clickJs(text, value), `click "${text}"`);
  if (action === "scroll") return until(page, scrollJs(text), `scroll "${text}"`);
  if (action === "type") return type(page, text, value, settle);
  if (action === "attach") return attach(page, text);
  throw new Error(`unknown step ${action}`);
}

/**
 * 장 = 이름 · 가짜 상태(`?shot=`, 빈 값 = 첫 실행, cafe = 예시 뒤, fail = cafe 에서 생성 실패) · 단계([동작, 보이는 글자, 넣을 값]) ·
 * 예시 장(e1~e6)은 target = 시뮬레이터에서 그 화면에서 처음 누를 요소를 내는 식. 마지막 wait 가 화면 준비 표시.
 */
export async function shotsFor(lang) {
  const msgs = JSON.parse(await readFile(join(here, `../../shared/messages.${lang}.json`), "utf8"));
  const t = (key) => {
    if (!(key in msgs)) throw new Error(`unknown message key ${key}`);
    return msgs[key];
  };
  const d = DATA[lang];
  const variantA = t("L_VARIANT_NAME").replace("{letter}", "A");
  const keyLabel = t("L_AI_KEY_LABEL").replace("{provider}", t("L_CONN_ANTHROPIC"));
  const settingsAi = [["click", t("L_SCREEN_SETTINGS")], ["wait", t("L_AI_FREE_TITLE")]];
  const openCafe = [["click", t("L_SCREEN_PROJECTS")], ["click", d.cafe], ["wait", t("L_LAYERS")]];
  const genForm = [["click", t("L_SCREEN_GENERATE")], ["type", t("L_FIELD_PROMPT"), d.cafe], ["attach", PHOTO], ["wait", PHOTO]];
  const submit = named(t("L_GEN_SUBMIT"));
  const send = named(t("L_EDIT_SEND"));
  const generated = [...genForm, ["click", ...submit], ["wait", t("I_RESULT_PICK")]];
  const picked = [...generated, ["click", variantA], ["click", t("L_RESULT_EDIT")], ["wait", t("L_LAYERS")]];
  // 수정 결과 요약의 가격 이동 줄 앞부분 — 좌표는 가짜 수정(fake/jobs.ts)만 정한다.
  const priceMoved = t("L_EDIT_SUM_MOVE").split("{from}")[0].replace("{name}", t("L_ROLE_PRICE")).trim();
  const titleOnCanvas = `document.querySelector(${JSON.stringify(`button[data-el][aria-label="${d.title}"]`)})`;
  return [
    { name: "01-home", shot: "", steps: [["wait", t("I_HOME_RECENT_EMPTY")]] },
    { name: "02-settings-ai", shot: "", steps: [["wait", t("I_HOME_RECENT_EMPTY")], ...settingsAi] },
    { name: "03-settings-key", shot: "cafe", steps: [...settingsAi, ["click", t("L_AI_KEY_ADD")], ["wait", keyLabel], ["scroll", keyLabel]] },
    { name: "04-settings-general", shot: "cafe", steps: [...settingsAi, ["click", t("L_SETTINGS_GENERAL")], ["wait", t("L_GENERAL_LANGUAGE")]] },
    { name: "05-preset-list", shot: "cafe", steps: [["click", t("L_SCREEN_PRESETS")], ["wait", d.squarePreset]] },
    {
      name: "e1-preset-cafe",
      shot: "cafe",
      steps: [["click", t("L_SCREEN_PRESETS")], ["click", t("L_SECTION_BRAND")], ["wait", t("L_COLOR_ADD")]],
      target: byText(t("L_SCREEN_GENERATE")),
    },
    { name: "e2-attach-photo", shot: "cafe", steps: genForm, target: byText(...submit) },
    { name: "e3-candidates", shot: "cafe", steps: generated, target: byText(variantA) },
    { name: "e4-pick", shot: "cafe", steps: picked, target: byText(...send) },
    {
      name: "e5-chat",
      shot: "cafe",
      steps: [...picked, ["type", t("L_FIELD_EDIT_MESSAGE"), d.editAsk], ["click", ...send], ["wait", priceMoved]],
      target: titleOnCanvas,
    },
    { name: "06-projects", shot: "cafe", steps: [["click", t("L_SCREEN_PROJECTS")], ["wait", d.otherProject]] },
    { name: "07-templates", shot: "cafe", steps: [["click", t("L_SCREEN_GENERATE")], ["wait", d.template], ["scroll", d.template]] },
    { name: "08-skills", shot: "cafe", steps: [...settingsAi, ["click", t("L_SETTINGS_SKILLS")], ["wait", t("L_SKILL_BUILTIN_ENGLISH_POLISH_TITLE")]] },
    { name: "e6-edit", shot: "cafe", steps: [...openCafe, ["click", d.title], ["wait", t("L_WEIGHT")]], target: byText(t("L_SCREEN_EXPORT")) },
    { name: "e7-export", shot: "cafe", steps: [...openCafe, ["click", t("L_SCREEN_EXPORT")], ["wait", t("L_EXPORT_FOLDER")]] },
    { name: "09-error", shot: "fail", steps: [...genForm, ["click", ...submit], ["wait", t("L_GEN_FAIL_TITLE")]] },
  ];
}
