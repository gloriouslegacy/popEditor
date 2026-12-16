// 가이드 예시(카페 봄 신메뉴 포스터)의 한국어 가짜 데이터. 시각은 가짜 시계(entry.ts, 2026-12-16 10:30 KST) 기준.
// 카페 시안은 fixtures/cafe.ko.json(사진·로고는 코드로 그린 fixtures/*.svg), 프로젝트·내 템플릿의 카페 시안은 예시 5 수정까지 마친 것.
import type { Design, Element, Preset, ProjectMeta } from "../../../src/domain";
import type { Variant } from "../../../src/ipc";
import messages from "../../../shared/messages.ko.json";
import fixtureAssets from "../fixtures/assets.json";
import cafeFixture from "../fixtures/cafe.ko.json";
import type { GuideData } from "./backend";
import { cafeEdit } from "./jobs";

type Box = Pick<Element, "id" | "x" | "y" | "w" | "h"> & { role: NonNullable<Element["role"]> };

const text = (box: Box, value: string, family: string, weight: number, size: number, color: string): Element => ({
  ...box,
  rotation: 0,
  kind: "text",
  text: value,
  font: { family, weight },
  size,
  color,
  align: "center",
  lineHeight: 1.2,
});

const shape = (box: Box, geom: "rect" | "ellipse", fill: string): Element => ({
  ...box,
  rotation: 0,
  kind: "shape",
  fill,
  stroke: null,
  ...(geom === "rect" ? { geom, radius: 0 } : { geom }),
});

const preset = (id: string, name: string, w: number, h: number, colors: string[], requiredTexts: string[], logos: string[] = []): Preset => ({
  v: 1,
  id,
  name,
  w,
  h,
  grid: { cols: 1, rows: 1 },
  outputs: ["png", "pdf"],
  dpi: 300,
  colorSpace: "srgb",
  fileNamePattern: "{project}_{preset}_{n}",
  brand: {
    logos,
    colors,
    titleFont: { family: "Pretendard", weight: 900 },
    bodyFont: { family: "Noto Sans KR", weight: 400 },
    requiredTexts,
    requiredTextPlacement: "bottomMargin",
  },
  safeMargin: { top: 150, bottom: 150, left: 150, right: 150 },
  logoAnchor: "tr",
});

const cafe = preset("c0ffee0000000a3a", "봄볕 카페 A3 세로", 3508, 4961, ["#E85D75", "#F6E7D8"], ["봄볕 카페"], [fixtureAssets.logo.key]);
const banner = preset("b0a2d00000001920", "가로 배너 FHD", 1920, 1080, ["#2E86AB"], []);
const square = preset("5a0a2e0000001080", "SNS 정사각", 1080, 1080, ["#F2A541"], []);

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

const bannerDesign: Design = {
  v: 1,
  canvas: { w: banner.w, h: banner.h, background: "#2E86AB" },
  elements: [
    shape({ id: "00000001", role: "deco", x: 1320, y: 240, w: 600, h: 600 }, "ellipse", "#A9DEF9"),
    text({ id: "00000002", role: "title", x: 120, y: 360, w: 1200, h: 150 }, "여름 빙수 페스티벌", "Pretendard", 900, 120, "#FFFFFF"),
    text({ id: "00000003", role: "subtitle", x: 120, y: 560, w: 1200, h: 80 }, "7월 한 달 동안", "Noto Sans KR", 400, 60, "#FFFFFF"),
  ],
};

const squareDesign: Design = {
  v: 1,
  canvas: { w: square.w, h: square.h, background: "#FFF4D6" },
  elements: [
    shape({ id: "00000001", role: "background", x: 0, y: 820, w: 1080, h: 260 }, "rect", "#F2A541"),
    text({ id: "00000002", role: "title", x: 90, y: 300, w: 900, h: 140 }, "주말 플리마켓", "Pretendard", 900, 110, "#3A2A20"),
    text({ id: "00000003", role: "body", x: 90, y: 900, w: 900, h: 60 }, "토요일 오후 1시~6시", "Noto Sans KR", 400, 44, "#FFFFFF"),
  ],
};

const meta = (id: string, name: string, p: Preset, createdAt: string, updatedAt: string): ProjectMeta => ({
  v: 1,
  id,
  name,
  createdAt,
  updatedAt,
  presetSourceId: p.id,
  preset: p,
  templateId: null,
  lastProvider: "claude",
  assets: {},
  attachments: [],
});

export const ko: GuideData = {
  language: "ko",
  presets: [cafe, banner, square],
  projects: [
    { meta: meta("c0ffee00000000e1", "봄 신메뉴 딸기 라떼 포스터", cafe, "2026-12-16T10:05:00+09:00", "2026-12-16T10:28:00+09:00"), design: cafeDesign },
    { meta: meta("b0a2d000000000e2", "여름 빙수 배너", banner, "2026-12-12T15:20:00+09:00", "2026-12-12T16:02:00+09:00"), design: bannerDesign },
    { meta: meta("5a0a2e00000000e3", "주말 플리마켓 안내", square, "2026-12-03T11:00:00+09:00", "2026-12-03T11:40:00+09:00"), design: squareDesign },
  ],
  templates: [{ id: "7e3a1a7e00000001", name: "카페 메뉴 포스터", orientation: "portrait", builtin: false, design: asTemplate(cafeDesign) }],
  usage: {
    claude: {
      plan: "Pro",
      fetchedAt: "2026-12-16T10:29:00+09:00",
      windows: [
        { kind: "fiveHour", usedPercent: 32, resetsAt: "2026-12-16T12:00:00+09:00", model: null, used: null, limit: null },
        { kind: "weekly", usedPercent: 18, resetsAt: "2026-12-20T09:00:00+09:00", model: null, used: null, limit: null },
      ],
    },
  },
  exportFolder: "C:\\Users\\Public\\Pictures\\popEditor",
  variants,
};
