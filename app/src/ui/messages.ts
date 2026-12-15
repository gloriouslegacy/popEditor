import { useSyncExternalStore } from "react";
import en from "../../shared/messages.en.json";
import ko from "../../shared/messages.ko.json";
import { pixelsText } from "./format";

export type MessageParams = Record<string, string | number>;
export type Language = "ko" | "en";

const catalogs: Record<Language, Record<string, string>> = { ko, en };
let language: Language = "ko";
const listeners = new Set<() => void>();

export const getLanguage = (): Language => language;

/** 화면 언어를 바꾸고 useLanguage 를 부른 컴포넌트를 다시 그린다(F14). */
export function setLanguage(next: Language): void {
  if (next === language) return;
  language = next;
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export const useLanguage = (): Language => useSyncExternalStore(subscribe, getLanguage);

/** 현재 언어 문구, 그 언어에 없는 키는 ko 문구(F14). 둘 다 없으면 undefined. */
function lookup(key: string): string | undefined {
  // 프로토타입 키(toString 등)는 카탈로그 키가 아니다.
  return [catalogs[language], catalogs.ko].find((c) => Object.hasOwn(c, key))?.[key];
}

/** 백엔드가 글자 대신 문구 키(`L_…`)를 실을 수 있는 param 이름(F14). */
const KEY_PARAMS = ["provider", "status", "field", "example", "card", "detail"];

function fill(template: string, params: MessageParams): string {
  return template.replace(/\{([A-Za-z_]\w*)\}/g, (whole, name: string) =>
    Object.hasOwn(params, name) ? String(params[name]) : whole,
  );
}

/**
 * KEY_PARAMS 값이 카탈로그의 `L_` 키면 현재 언어 문구(안의 `{x}` 는 원래 params 로 한 번)로,
 * ko 일 때 E_IMAGE_PIXELS 의 숫자 `limit` 는 만 단위로 바꾼다. 그 밖의 값은 그대로.
 */
function resolveParams(code: string, params: MessageParams): MessageParams {
  const out = { ...params };
  for (const name of KEY_PARAMS) {
    const value = params[name];
    const text = typeof value === "string" && value.startsWith("L_") ? lookup(value) : undefined;
    if (text !== undefined) out[name] = fill(text, params);
  }
  const limit = String(params.limit);
  // shortcut: en 은 숫자 그대로, en 표기(쉼표)는 pixelsText 가 언어를 따르게 되면(#21 s55b-fmt-date) 그쪽으로
  if (code === "E_IMAGE_PIXELS" && language === "ko" && /^\d+$/.test(limit)) out.limit = pixelsText(Number(limit));
  return out;
}

/**
 * 현재 언어 카탈로그 문구의 `{name}` 을 params 로 한 번에 바꾼다(키 param 해석은 resolveParams).
 * 값 안의 `{…}` 는 다시 바꾸지 않고, params 에 없는 이름은 그대로 둔다. 두 카탈로그 모두 없는 키면 코드 그대로.
 */
export function format(code: string, params: MessageParams = {}): string {
  const template = lookup(code);
  if (template === undefined) {
    // eslint-disable-next-line no-console -- DEV 전용, ui 는 ipc 를 import 할 수 없음(ui/CLAUDE.md)
    if (import.meta.env.DEV) console.warn(`Missing message key: ${code}`);
    return code;
  }
  return fill(template, resolveParams(code, params));
}

/** 화면·대화상자 표시 형식 `코드: 문구`(F1, baseline D6). */
export function formatError(err: { code: string; params?: MessageParams }): string {
  return `${err.code}: ${format(err.code, err.params)}`;
}
