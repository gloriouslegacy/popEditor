// canvas/layoutMemo: 레이아웃 결과 메모(render.md R5). 레이아웃 함수는 바깥(features → ipc fonts.layout)이 넘긴다.
import { useEffect, useRef, useState } from "react";
import { limits, type Align, type Design, type Element, type TextLayout } from "../domain";
import type { Layouts } from "./DesignView";
import { ensureFonts, type FontUrlOf } from "./fontFaces";

/** 레이아웃 입력 한 요소(백엔드 `TextInput` 과 같은 모양). width 는 요소 폭 `el.w`. */
export type LayoutInput = { content: string; family: string; weight: number; size: number; lineHeight: number; width: number; align: Align };

/** 입력 묶음 → 같은 순서의 레이아웃(예: ipc `fonts.layout`). */
export type LayoutFetch = (texts: LayoutInput[]) => Promise<TextLayout[]>;

/** R5: 최대 500개 LRU. */
export const MEMO_MAX = 500;

type TextEl = Extract<Element, { kind: "text" }>;

const inputOf = (el: TextEl): LayoutInput => ({
  content: el.text,
  family: el.font.family,
  weight: el.font.weight,
  size: el.size,
  lineHeight: el.lineHeight,
  width: el.w,
  align: el.align,
});

/** 키 = 레이아웃 입력 전체. 위치·회전·색은 빠지므로 이동해도 다시 부르지 않는다. */
const keyOf = (i: LayoutInput) => JSON.stringify([i.content, i.family, i.weight, i.size, i.lineHeight, i.align, i.width]);

export class LayoutMemo {
  private readonly entries = new Map<string, TextLayout>();
  private version: number | undefined;

  /** 시안의 텍스트 요소 레이아웃. 메모에 없는 키만 묶어 부르고(호출당 elementsMax 개), 폰트 목록 버전이 바뀌면 전부 버린다. */
  async layoutsFor(design: Design, fetch: LayoutFetch, fontVersion: number): Promise<Layouts> {
    if (this.version !== fontVersion) {
      this.entries.clear();
      this.version = fontVersion;
    }
    const texts = design.elements.filter((el): el is TextEl => el.kind === "text");
    const keys = texts.map((el) => keyOf(inputOf(el)));
    const found = new Map<string, TextLayout>();
    const missing = new Map<string, LayoutInput>();
    texts.forEach((el, i) => {
      const hit = this.get(keys[i]);
      if (hit) found.set(keys[i], hit);
      else missing.set(keys[i], inputOf(el));
    });
    const todo = [...missing];
    for (let i = 0; i < todo.length; i += limits.elementsMax) {
      const part = todo.slice(i, i + limits.elementsMax);
      const got = await fetch(part.map(([, input]) => input));
      part.forEach(([key], j) => {
        found.set(key, got[j]);
        // 기다리는 동안 폰트 목록이 바뀌었으면 옛 결과는 메모에 넣지 않는다.
        if (this.version === fontVersion) this.set(key, got[j]);
      });
    }
    return Object.fromEntries(texts.map((el, i) => [el.id, found.get(keys[i])]));
  }

  private get(key: string): TextLayout | undefined {
    const hit = this.entries.get(key);
    if (hit) {
      this.entries.delete(key);
      this.entries.set(key, hit);
    }
    return hit;
  }

  private set(key: string, layout: TextLayout) {
    this.entries.delete(key);
    this.entries.set(key, layout);
    if (this.entries.size > MEMO_MAX) this.entries.delete(this.entries.keys().next().value!);
  }
}

/** 화면 전체가 같은 메모를 쓴다(카드·갤러리·편집기). */
const shared = new LayoutMemo();

export type LayoutDeps = {
  /** 렌더마다 새로 만들어도 된다. 다시 계산하지 않고 다음 계산 때 최신 함수를 쓴다(결과를 바꾸는 폰트 변화는 fontVersion 으로). */
  fetch: LayoutFetch;
  fontUrlOf: FontUrlOf;
  /** 업로드 폰트 목록 버전. 바뀌면 메모를 비운다. */
  fontVersion: number;
};

type LayoutResult = { layouts: Layouts; error: unknown };
const PENDING: LayoutResult = { layouts: {}, error: null };

/** 시안 → 레이아웃(글꼴 로드까지 끝난 것). 지금 시안·버전의 결과가 오기 전엔 비어 있고(옛 결과·오류를 내지 않음), 실패하면 `error` 에 원인을 담는다(로그·문구는 부르는 쪽). */
export function useLayouts(design: Design, { fetch, fontUrlOf, fontVersion }: LayoutDeps) {
  const fns = useRef({ fetch, fontUrlOf });
  useEffect(() => {
    fns.current = { fetch, fontUrlOf };
  });
  const [state, setState] = useState<{ design: Design; fontVersion: number; result: LayoutResult } | null>(null);
  useEffect(() => {
    let live = true;
    const { fetch, fontUrlOf } = fns.current;
    const done = (result: LayoutResult) => live && setState({ design, fontVersion, result });
    shared
      .layoutsFor(design, fetch, fontVersion)
      .then(async (layouts) => {
        await ensureFonts(layouts, fontUrlOf);
        return layouts;
      })
      .then(
        (layouts) => done({ layouts, error: null }),
        (error: unknown) => done({ layouts: {}, error }),
      );
    return () => {
      live = false;
    };
  }, [design, fontVersion]);
  return state?.design === design && state.fontVersion === fontVersion ? state.result : PENDING;
}
