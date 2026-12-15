import { describe, expect, it } from "vitest";
import en from "../../shared/messages.en.json";
import ko from "../../shared/messages.ko.json";

type Catalog = Record<string, string>;

const HANGUL = /[가-힣ㄱ-ㅎㅏ-ㅣ]/;
const HANGUL_ALLOWED = new Set(["L_LANG_KO"]);

function placeholders(text: string): string[] {
  return [...new Set([...text.matchAll(/\{([A-Za-z_]\w*)\}/g)].map((m) => m[1]))].sort();
}

function keyProblems(a: Catalog, b: Catalog): string[] {
  const missing = Object.keys(a).filter((k) => !Object.hasOwn(b, k));
  const extra = Object.keys(b).filter((k) => !Object.hasOwn(a, k));
  return [...missing.map((k) => `en 에 없음: ${k}`), ...extra.map((k) => `ko 에 없음: ${k}`)];
}

function placeholderProblems(a: Catalog, b: Catalog): string[] {
  return Object.keys(a)
    .filter((k) => Object.hasOwn(b, k))
    .filter((k) => placeholders(a[k]).join(",") !== placeholders(b[k]).join(","))
    .map((k) => `${k}: ko {${placeholders(a[k]).join(",")}} en {${placeholders(b[k]).join(",")}}`);
}

function hangulKeys(c: Catalog): string[] {
  return Object.keys(c).filter((k) => !HANGUL_ALLOWED.has(k) && HANGUL.test(c[k]));
}

function firstOrderDiff(a: Catalog, b: Catalog): string | undefined {
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  const i = ka.findIndex((k, n) => k !== kb[n]);
  return i < 0 && ka.length === kb.length ? undefined : `${i}번째: ko ${ka[i]} en ${kb[i]}`;
}

describe("문구 파일 ko·en (T14.1)", () => {
  it("키 집합이 같다", () => {
    expect(keyProblems(ko, en)).toEqual([]);
  });

  it("키마다 자리표시 이름 집합이 같다", () => {
    expect(placeholderProblems(ko, en)).toEqual([]);
  });

  it("en 값에 한글이 없다(L_LANG_KO 만 허용)", () => {
    expect(hangulKeys(en)).toEqual([]);
  });

  it("키 순서가 같다", () => {
    expect(firstOrderDiff(ko, en)).toBeUndefined();
  });

  it("깨진 사본은 키 이름으로 잡아낸다", () => {
    const withExtra: Catalog = { ...en, X_ONLY_EN: "x" };
    delete withExtra.E_RANGE;
    expect(keyProblems(ko, withExtra)).toEqual(["en 에 없음: E_RANGE", "ko 에 없음: X_ONLY_EN"]);
    expect(placeholderProblems(ko, { ...en, E_RANGE: "{field} {min}" })).toEqual([
      expect.stringContaining("E_RANGE"),
    ]);
    expect(hangulKeys({ ...en, E_RANGE: "범위" })).toEqual(["E_RANGE"]);
    expect(firstOrderDiff(ko, withExtra)).toBeDefined();
  });
});
