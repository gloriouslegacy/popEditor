import catalog from "../../shared/messages.ko.json";

export type MessageParams = Record<string, string | number>;

const messages: Record<string, string> = catalog;

/**
 * 카탈로그 문구의 `{name}` 을 params 로 한 번에 바꾼다(백엔드 error.rs render 와 같은 규칙).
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
  return template.replace(/\{([A-Za-z_]\w*)\}/g, (whole, name: string) =>
    Object.hasOwn(params, name) ? String(params[name]) : whole,
  );
}

/** 화면·대화상자 표시 형식 `코드: 문구`(F1, baseline D6). */
export function formatError(err: { code: string; params?: MessageParams }): string {
  return `${err.code}: ${format(err.code, err.params)}`;
}
