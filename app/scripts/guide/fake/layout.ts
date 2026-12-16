// `fonts_layout` 근사(메인 결정 M1): Chrome 글자 폭(measureText)으로 공백 뒤에서 나누는 탐욕 줄바꿈 — 한글 어절을 자르지 않는 keep-all 흉내.
// 실제 앱(render 크레이트)과 줄바꿈 위치가 한두 글자 다를 수 있다. 화면 그리기는 줄·런의 textRange·x·baselineY 만 쓰므로 glyphs 는 비운다.
import type { FontRef, LayoutLine, TextLayout } from "../../../src/domain";
import type { fonts } from "../../../src/ipc";

type Face = { font: FontRef; css: string };
type Range = [number, number];

const ctx = new OffscreenCanvas(1, 1).getContext("2d") as OffscreenCanvasRenderingContext2D;
const encoder = new TextEncoder();
const faces = new Map<string, Promise<Face>>();

/** 백엔드 FontSet::nearest 와 같은 규칙(같은 패밀리의 가장 가까운 굵기, 같으면 가벼운 쪽). 재기 전에 그 파일을 내부 이름으로 등록해 잰 폭이 매번 같다. */
function face(list: fonts.FontFamily[], family: string, weight: number): Promise<Face> {
  const files = list.find((f) => f.family === family)?.files ?? [];
  const file = [...files].sort((a, b) => Math.abs(a.weight - weight) - Math.abs(b.weight - weight) || a.weight - b.weight)[0];
  if (!file) throw new Error(`fake layout: unknown font ${family}`);
  const css = `guide-layout-${file.asset.replace(/\W/g, "-")}`;
  let done = faces.get(css);
  if (!done) {
    done = new FontFace(css, `url("http://popasset.localhost/${file.asset}")`).load().then((f) => {
      document.fonts.add(f);
      return { font: { family, weight: file.weight }, css };
    });
    faces.set(css, done);
  }
  return done;
}

/** 나눌 수 있는 자리(공백 다음 글자 앞)와 강제 줄바꿈(줄바꿈 문자 다음·글 끝). */
function* candidates(text: string): Generator<[number, boolean]> {
  for (let i = 1; i < text.length; i++) {
    if (text[i - 1] === "\n") yield [i, true];
    else if (/\s/.test(text[i - 1]) && !/\s/.test(text[i])) yield [i, false];
  }
  yield [text.length, true];
}

/** render `break_lines` 와 같은 탐욕 나눔: 후보에서 나누고, 혼자서도 넘치는 어절은 글자 사이에서. 끝 공백은 줄에 걸어 두고 폭에 안 셈. */
function breakLines(text: string, widthOf: (a: number, b: number) => number, max: number): Range[] {
  const lines: Range[] = [];
  let start = 0;
  let last = 0;
  for (const [pos, hard] of candidates(text)) {
    if (last > start && widthOf(start, pos) > max) {
      lines.push([start, last]);
      start = last;
    }
    if (widthOf(start, pos) > max) {
      for (let i = start + 1, prev = start; i <= pos; prev = i++) {
        if (prev > start && !/\s/.test(text[i - 1]) && widthOf(start, i) > max) {
          lines.push([start, prev]);
          start = prev;
        }
      }
    }
    last = pos;
    if (hard) {
      lines.push([start, pos]);
      start = pos;
    }
  }
  return lines;
}

/** 요소 하나. 첫 기준선은 render 와 같이 줄 높이 안에서 글꼴 위·아래 높이를 가운데 둔 자리. */
async function layoutOne(input: fonts.TextInput, list: fonts.FontFamily[]): Promise<TextLayout> {
  const { font, css } = await face(list, input.family, input.weight);
  ctx.font = `${input.size}px "${css}"`;
  const text = input.content;
  const visible = (a: number, b: number) => a + text.slice(a, b).trimEnd().length;
  const widthOf = (a: number, b: number) => ctx.measureText(text.slice(a, visible(a, b))).width;
  const byte = (i: number) => encoder.encode(text.slice(0, i)).length;
  const { fontBoundingBoxAscent: asc, fontBoundingBoxDescent: desc } = ctx.measureText("가");
  const lineH = input.lineHeight * input.size;
  const first = (lineH - (asc + desc)) / 2 + asc;
  const lines = breakLines(text, widthOf, input.width).map(([a, b], i): LayoutLine => {
    const end = visible(a, b);
    const width = widthOf(a, b);
    const textRange = { start: byte(a), end: byte(end) };
    const x = input.align === "left" ? 0 : input.align === "center" ? (input.width - width) / 2 : input.width - width;
    const runs = end > a ? [{ font, textRange, width, glyphs: [] }] : [];
    return { textRange, x, baselineY: first + i * lineH, width, runs };
  });
  return { lines, contentHeight: lines.length * lineH, fallback: false };
}

/** 가짜 `fonts_layout`: 입력과 같은 순서의 레이아웃. `list` = 가짜 `fonts_list` 의 폰트. */
export const layout = (texts: fonts.TextInput[], list: fonts.FontFamily[]): Promise<TextLayout[]> =>
  Promise.all(texts.map((t) => layoutOne(t, list)));
