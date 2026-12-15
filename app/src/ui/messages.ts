import catalog from "../../shared/messages.ko.json";
import { pixelsText } from "./format";

export type MessageParams = Record<string, string | number>;

const messages: Record<string, string> = catalog;

/** 백엔드가 글자 대신 문구 키(`L_…`)를 실을 수 있는 param 이름(F14). */
const KEY_PARAMS = ["provider", "status", "field", "example", "card", "detail"];

function fill(template: string, params: MessageParams): string {
  return template.replace(/\{([A-Za-z_]\w*)\}/g, (whole, name: string) =>
    Object.hasOwn(params, name) ? String(params[name]) : whole,
  );
}

/**
 * KEY_PARAMS 값이 카탈로그의 `L_` 키면 그 문구(안의 `{x}` 는 원래 params 로 한 번)로,
 * E_IMAGE_PIXELS 의 숫자 `limit` 는 만 단위로 바꾼다. 그 밖의 값은 그대로.
 */
function resolveParams(code: string, params: MessageParams): MessageParams {
  const out = { ...params };
  for (const name of KEY_PARAMS) {
    const value = params[name];
    if (typeof value === "string" && value.startsWith("L_") && Object.hasOwn(messages, value)) {
      out[name] = fill(messages[value], params);
    }
  }
  const limit = String(params.limit);
  if (code === "E_IMAGE_PIXELS" && /^\d+$/.test(limit)) out.limit = pixelsText(Number(limit));
  return out;
}

/**
 * 카탈로그 문구의 `{name}` 을 params 로 한 번에 바꾼다(키 param 해석은 resolveParams).
 * 값 안의 `{…}` 는 다시 바꾸지 않고, params 에 없는 이름은 그대로 둔다. 없는 키면 코드 그대로.
 */
export function format(code: string, params: MessageParams = {}): string {
  // 프로토타입 키(toString 등)는 카탈로그 키가 아니다.
  const template = Object.hasOwn(messages, code) ? messages[code] : undefined;
  if (template === undefined) {
    // eslint-disable-next-line no-console -- DEV 전용, ui 는 ipc 를 import 할 수 없음(ui/CLAUDE.md)
    if (import.meta.env.DEV) console.warn(`messages.ko.json 에 없는 키: ${code}`);
    return code;
  }
  return fill(template, resolveParams(code, params));
}

/** 화면·대화상자 표시 형식 `코드: 문구`(F1, baseline D6). */
export function formatError(err: { code: string; params?: MessageParams }): string {
  return `${err.code}: ${format(err.code, err.params)}`;
}
