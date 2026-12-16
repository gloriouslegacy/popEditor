// 가이드 예시(카페 봄 신메뉴 포스터)의 한국어 가짜 데이터. 시각은 가짜 시계(entry.ts, 2026-12-16 10:30 KST) 기준.
// 사진·로고 그림은 아직 없어 이미지 요소는 빈 자리(src null)다.
import type { Design, Element, Preset, ProjectMeta } from "../../../src/domain";
import type { GuideData } from "./backend";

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

const slot = (box: Box): Element => ({ ...box, rotation: 0, kind: "image", src: null, fit: "contain" });

const preset = (id: string, name: string, w: number, h: number, colors: string[], requiredTexts: string[]): Preset => ({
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
    logos: [],
    colors,
    titleFont: { family: "Pretendard", weight: 900 },
    bodyFont: { family: "Noto Sans KR", weight: 400 },
    requiredTexts,
    requiredTextPlacement: "bottomMargin",
  },
  safeMargin: { top: 150, bottom: 150, left: 150, right: 150 },
  logoAnchor: "tr",
});

const cafe = preset("c0ffee0000000a3a", "봄볕 카페 A3 세로", 3508, 4961, ["#E85D75", "#F6E7D8"], ["봄볕 카페"]);
const banner = preset("b0a2d00000001920", "가로 배너 FHD", 1920, 1080, ["#2E86AB"], []);
const square = preset("5a0a2e0000001080", "SNS 정사각", 1080, 1080, ["#F2A541"], []);

const cafeDesign: Design = {
  v: 1,
  canvas: { w: cafe.w, h: cafe.h, background: "#F6E7D8" },
  elements: [
    shape({ id: "00000001", role: "background", x: 0, y: 4161, w: 3508, h: 800 }, "rect", "#E85D75"),
    shape({ id: "00000002", role: "deco", x: 754, y: 1500, w: 2000, h: 2000 }, "ellipse", "#F9C5CF"),
    slot({ id: "00000003", role: "product", x: 954, y: 1700, w: 1600, h: 1600 }),
    slot({ id: "00000004", role: "logo", x: 2900, y: 200, w: 400, h: 400 }),
    text({ id: "00000005", role: "subtitle", x: 300, y: 500, w: 2908, h: 220 }, "봄 신메뉴", "Pretendard", 700, 180, "#E85D75"),
    text({ id: "00000006", role: "title", x: 300, y: 760, w: 2908, h: 560 }, "딸기 라떼", "Pretendard", 900, 460, "#3A2A20"),
    text({ id: "00000007", role: "price", x: 300, y: 3500, w: 2908, h: 400 }, "5,500원", "Pretendard", 700, 320, "#E85D75"),
    text({ id: "00000008", role: "required", x: 300, y: 4400, w: 2908, h: 240 }, "봄볕 카페", "Noto Sans KR", 700, 180, "#FFFFFF"),
  ],
};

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
  templates: [{ id: "7e3a1a7e00000001", name: "카페 메뉴 포스터", orientation: "portrait", builtin: false, design: cafeDesign }],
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
};
