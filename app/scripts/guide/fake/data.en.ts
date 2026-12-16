// 가이드 예시의 영어 가짜 데이터(F16 — English 이미지에 한국어 가짜 데이터가 찍히지 않게). 크기·색·시각·사용량은 data.ko.ts 를 그대로 쓰고 글만 영어로.
// 카페 시안은 fixtures/cafe.en.json(영어 글이 두 줄로 나뉘어 배치가 다름), 프로젝트·내 템플릿의 카페 시안은 예시 5 수정까지 마친 것.
import type { Design, Element, Preset } from "../../../src/domain";
import type { Variant } from "../../../src/ipc";
import messages from "../../../shared/messages.en.json";
import cafeFixture from "../fixtures/cafe.en.json";
import type { GuideData } from "./backend";
import { ko } from "./data.ko";
import { cafeEdit } from "./jobs";

/** 텍스트 요소의 글만 문서 순서대로 바꾼다(위치·글꼴은 그대로). */
const retext = (design: Design, texts: string[]): Design => {
  let i = 0;
  return { ...design, elements: design.elements.map((el) => (el.kind === "text" ? { ...el, text: texts[i++] } : el)) };
};

const [cafeKo, bannerKo, squareKo] = ko.presets;
const cafe: Preset = { ...cafeKo, name: "Sunny Spring Café A3 Portrait", brand: { ...cafeKo.brand, requiredTexts: ["Sunny Spring Café"] } };
const presets = [cafe, { ...bannerKo, name: "Landscape Banner FHD" }, { ...squareKo, name: "Social Square" }];

const variants = cafeFixture.variants.map((v) => ({ ...v, warnings: [], imageAsText: false })) as Variant[];
const cafeDesign = cafeEdit(variants[0].design).design;

const PLACEHOLDER_ROLES = ["title", "subtitle", "body", "price", "required"];
/** 백엔드 템플릿 저장(core from_design)과 같이: 이미지는 빈 자리, 글은 역할별 기본 글(L_DEFAULT_TEXT_*). */
const asTemplate = (design: Design): Design => ({
  ...design,
  elements: design.elements.map((el): Element => {
    if (el.kind === "image") return { ...el, src: null };
    if (el.kind !== "text") return el;
    const role = el.role && PLACEHOLDER_ROLES.includes(el.role) ? el.role : "text";
    return { ...el, text: (messages as Record<string, string>)[`L_DEFAULT_TEXT_${role.toUpperCase()}`] };
  }),
});

/** ko 프로젝트와 같은 순서(카페·배너·정사각 — 프로젝트 i 는 프리셋 i 로 만든 것). */
const named: [string, Design][] = [
  ["Spring latte poster", cafeDesign],
  ["Summer shaved ice banner", retext(ko.projects[1].design, ["Shaved Ice Fest", "All of July"])],
  ["Weekend flea market notice", retext(ko.projects[2].design, ["Flea Market", "Saturday 1 PM-6 PM"])],
];
const projects = named.map(([name, design], i) => ({ meta: { ...ko.projects[i].meta, name, preset: presets[i] }, design }));

export const en: GuideData = {
  ...ko,
  language: "en",
  presets,
  projects,
  templates: [{ id: "7e3a1a7e00000001", name: "Cafe menu poster", orientation: "portrait", builtin: false, design: asTemplate(cafeDesign) }],
  variants,
};
