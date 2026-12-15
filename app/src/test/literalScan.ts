// 시험 전용(T14.9): 주석 밖 한글이 있는 줄을 찾는 상태 기계. 완전한 파서가 아니라 리터럴·JSX 글자·식별자를 가리지 않고 센다.
export type SourceLang = "ts" | "rs";

const HANGUL = /[ᄀ-ᇿㄱ-ㆎ가-힣]/;
const LOG_ARGS = /(?:\b(?:log|error|warn|info|debug|trace)!|\.with_cause)\s*$/;
const CFG_TEST = /^#\[\s*cfg\s*\(\s*test\s*\)\s*\]$/;
const ATTR = /#!?\[/y;
const RAW = /b?r(#*)"/y;
const CHAR = /'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'/y;

const CFG_TEST_MOD =
  /#\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*(?:#\[\s*path\s*=\s*"([^"]+)"\s*\]\s*)?(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/g;

type Skip = { open: string; close: string; depth: number; start: number };

/** `#[cfg(test)] mod x;` 로 선언된 시험 전용 파일 경로(Rust 모듈 경로 규칙, `#[path]` 는 선언 파일 폴더 기준). */
export function testModuleFiles(path: string, src: string): string[] {
  const dir = path.slice(0, path.lastIndexOf("/") + 1);
  const stem = path.slice(dir.length, -".rs".length);
  const base = ["mod", "lib", "main"].includes(stem) ? dir : `${dir}${stem}/`;
  return [...src.matchAll(CFG_TEST_MOD)].flatMap(([, file, name]) =>
    file ? [dir + file] : [`${base}${name}.rs`, `${base}${name}/mod.rs`],
  );
}

function at(re: RegExp, src: string, i: number): RegExpExecArray | null {
  re.lastIndex = i;
  return re.exec(src);
}

function quoteEnd(src: string, i: number, multiline: boolean): number {
  let j = i + 1;
  while (j < src.length) {
    const c = src[j];
    if (c === "\\") j += 2;
    else if (c === src[i]) return j + 1;
    else if (c === "\n" && !multiline) return j;
    else j++;
  }
  return j;
}

function blockEnd(src: string, i: number, nested: boolean): number {
  let depth = 0;
  let j = i;
  while (j < src.length) {
    const two = src.slice(j, j + 2);
    if (two === "/*" && (nested || depth === 0)) {
      depth++;
      j += 2;
    } else if (two === "*/") {
      j += 2;
      if (--depth === 0) return j;
    } else j++;
  }
  return j;
}

function rustTextEnd(src: string, i: number): number | null {
  if (src[i] === "'") {
    const m = at(CHAR, src, i);
    return m ? i + m[0].length : null;
  }
  const raw = /\w/.test(src[i - 1] ?? "") ? null : at(RAW, src, i);
  if (!raw) return null;
  const close = src.indexOf(`"${raw[1]}`, i + raw[0].length);
  return close < 0 ? src.length : close + 1 + raw[1].length;
}

function tokenEnd(src: string, i: number, rs: boolean): { to: number; text: boolean } | null {
  const two = src.slice(i, i + 2);
  if (two === "//") {
    const nl = src.indexOf("\n", i);
    return { to: nl < 0 ? src.length : nl, text: false };
  }
  if (two === "/*") return { to: blockEnd(src, i, rs), text: false };
  const c = src[i];
  if (c === '"' || (!rs && (c === "'" || c === "`"))) return { to: quoteEnd(src, i, rs || c === "`"), text: true };
  const to = rs ? rustTextEnd(src, i) : null;
  return to === null ? null : { to, text: true };
}

export function hangulLines(src: string, lang: SourceLang): number[] {
  const rs = lang === "rs";
  const hits = new Set<number>();
  let line = 1;
  let i = 0;
  let skip: Skip | null = null;
  let testItem = false;
  const take = (to: number, count: boolean) => {
    for (; i < to; i++) {
      if (src[i] === "\n") line++;
      else if (count && !skip && HANGUL.test(src[i])) hits.add(line);
    }
  };
  while (i < src.length) {
    const token = tokenEnd(src, i, rs);
    if (token) {
      take(token.to, token.text);
      continue;
    }
    const c = src[i];
    if (skip) {
      if (c === skip.open) skip.depth++;
      else if (c === skip.close && --skip.depth === 0) {
        testItem = skip.open === "[" && CFG_TEST.test(src.slice(skip.start, i + 1));
        skip = null;
      }
    } else if (rs) {
      if (testItem && c === ";") testItem = false;
      else if (testItem && c === "{") skip = { open: "{", close: "}", depth: 1, start: i };
      else if (at(ATTR, src, i)) skip = { open: "[", close: "]", depth: 0, start: i };
      else if (c === "(" && LOG_ARGS.test(src.slice(Math.max(0, i - 40), i))) {
        skip = { open: "(", close: ")", depth: 1, start: i };
      }
    }
    take(i + 1, true);
  }
  return [...hits];
}
