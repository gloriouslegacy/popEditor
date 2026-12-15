import { describe, expect, it } from "vitest";
import { hangulLines, testModuleFiles, type SourceLang } from "./literalScan";

type Sources = Record<string, string>;

const TS_SOURCES = import.meta.glob<string>("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true });
const RS_SOURCES = import.meta.glob<string>(
  ["../../src-tauri/src/**/*.rs", "../../src-tauri/crates/*/src/**/*.rs"],
  { query: "?raw", import: "default", eager: true },
);

const EXCLUDED = [
  /\.test\.tsx?$/,
  /\.testkit\./,
  /_tests\.rs$/,
  /(^|\/)tests\//,
  /^src\/test\//,
  /^src\/domain\/gen\//,
];

const ALLOWED: Record<string, string> = {
  "src-tauri/src/jobs/prompt.rs": "AI 생성 지시문은 한국어 한 벌(F14)",
  "src-tauri/src/jobs/edit_prompt.rs": "AI 수정 지시문은 한국어 한 벌(F14)",
  "src-tauri/src/jobs/skill_block.rs": "AI 지시문 스킬 구역 문구는 한국어 한 벌(F14·F15)",
};

function appPath(key: string): string {
  return new URL(key, "file:///app/src/test/").pathname.slice("/app/".length);
}

function scanned(files: Sources): [string, string][] {
  const all = Object.entries(files).map(([key, src]): [string, string] => [appPath(key), src]);
  const testModules = new Set(all.flatMap(([path, src]) => (path.endsWith(".rs") ? testModuleFiles(path, src) : [])));
  return all.filter(
    ([path]) => !EXCLUDED.some((re) => re.test(path)) && !testModules.has(path) && !Object.hasOwn(ALLOWED, path),
  );
}

function violations(files: Sources, lang: SourceLang): string[] {
  return scanned(files).flatMap(([path, src]) => hangulLines(src, lang).map((line) => `${path}:${line}`));
}

describe("운영 코드 한글 리터럴 0 (T14.9)", () => {
  it("두 언어 소스를 실제로 읽는다", () => {
    expect(scanned(TS_SOURCES).length).toBeGreaterThan(50);
    expect(scanned(RS_SOURCES).length).toBeGreaterThan(50);
    const rsPaths = Object.keys(RS_SOURCES).map(appPath);
    expect(Object.keys(ALLOWED).filter((p) => !rsPaths.includes(p))).toEqual([]);
  });

  it("TS 운영 코드에 한글 리터럴이 없다", () => {
    expect(violations(TS_SOURCES, "ts")).toEqual([]);
  });

  it("Rust 운영 코드에 한글 리터럴이 없다", () => {
    expect(violations(RS_SOURCES, "rs")).toEqual([]);
  });
});

describe("literalScan 견본", () => {
  it("TS: 문자열·템플릿·JSX 글자는 세고 주석은 뺀다", () => {
    const src = [
      'const a = "안녕";',
      "const b = `템플릿 ${a}`;",
      "const c = <p>안녕</p>;",
      "// 줄 주석 안녕",
      "/* 블록 주석 안녕 */",
      "const d = <p>{/* 주석 안녕 */}</p>;",
      'const e = "// 안녕";',
      "const f = 'x'; // 주석 안녕",
    ].join("\n");
    expect(hangulLines(src, "ts")).toEqual([1, 2, 3, 7]);
  });

  it("Rust: 리터럴은 세고 주석·로그·with_cause·속성·cfg(test) 는 뺀다", () => {
    const src = [
      'let a = "안녕";',
      "/// 문서 안녕",
      "//! 모듈 안녕",
      "/* 바깥 /* 중첩 */ 안녕 */",
      'log::warn!("경고 {x}", x = "값");',
      "warn!(",
      '    "여러 줄 안녕"',
      ");",
      'Err(e).with_cause("원인 안녕")',
      '#[expect(clippy::x, reason = "사유 안녕")]',
      "#[cfg(test)]",
      "mod tests {",
      '    fn f() { let s = "안녕"; }',
      "}",
      '#[cfg(test)] mod t; const B: &str = "밖";',
      "fn g<'a>(s: &'a str) -> &'a str { \"수명 뒤\" }",
      "let q = '\"'; // 주석 안녕",
      'let r = r#"원시 "안녕""#;',
    ].join("\n");
    expect(hangulLines(src, "rs")).toEqual([1, 15, 16, 18]);
  });

  it("Rust: #[cfg(test)] 로 선언된 모듈 파일을 찾는다", () => {
    const src = ["#[cfg(test)]", "mod bench;", "#[cfg(test)]", '#[path = "x_tests.rs"]', "mod tests;", "mod live;"].join("\n");
    expect(testModuleFiles("src-tauri/src/jobs/mod.rs", src)).toEqual([
      "src-tauri/src/jobs/bench.rs",
      "src-tauri/src/jobs/bench/mod.rs",
      "src-tauri/src/jobs/x_tests.rs",
    ]);
    expect(testModuleFiles("src-tauri/src/jobs/edit.rs", "#[cfg(test)] mod t;")).toEqual([
      "src-tauri/src/jobs/edit/t.rs",
      "src-tauri/src/jobs/edit/t/mod.rs",
    ]);
  });
});
