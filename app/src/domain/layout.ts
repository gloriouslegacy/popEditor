import type { FontRef } from "./gen/FontRef";

/** 백엔드 `fonts_layout` 응답(render::layout `TextLayout`, serde camelCase). 범위는 content 의 UTF-8 바이트 위치. */
export type ByteRange = { start: number; end: number };
export type LayoutGlyph = { id: number; cluster: number; xAdvance: number; xOffset: number; yOffset: number };
export type LayoutRun = { font: FontRef; textRange: ByteRange; width: number; glyphs: LayoutGlyph[] };
/** 요소 좌표계(px). x 는 정렬 반영, baselineY 는 기준선. */
export type LayoutLine = { textRange: ByteRange; x: number; baselineY: number; width: number; runs: LayoutRun[] };
/** `fallback` = 대체 글꼴로 그린 글자 있음. */
export type TextLayout = { lines: LayoutLine[]; contentHeight: number; fallback: boolean };
