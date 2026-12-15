/** API 키 최대 길이(코드 포인트 수, 백엔드 ai/keys.rs MAX_CHARS 와 같음). */
const MAX_CHARS = 512;

/** 유니코드 공백(\s 는 U+0085 를 빼고 White_Space 전부 + U+FEFF)·제어 문자(Cc). */
const FORBIDDEN = /[\s\p{Cc}]/u;

export type KeyError = { code: "E_FORMAT"; params: Record<string, string> };

/**
 * 키 즉시 검증(F2): 코드 포인트 1~512, 공백·제어 문자 불가 — 백엔드 keys::validate 와 거의 같은 규칙.
 * U+FEFF 등 일부 문자는 화면이 백엔드보다 약간 더 엄격하다(백엔드가 최종).
 * 오류 params 는 백엔드와 같은 field·example 뿐이고 키 원문은 담지 않는다.
 */
export function validateKey(s: string): KeyError | null {
  const n = [...s].length;
  if (n >= 1 && n <= MAX_CHARS && !FORBIDDEN.test(s)) return null;
  const params = { field: "L_FIELD_API_KEY", example: "L_EXAMPLE_CHARS_NO_SPACE", max: String(MAX_CHARS) };
  return { code: "E_FORMAT", params };
}
