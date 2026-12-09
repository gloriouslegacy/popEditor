import { defineConfig, globalIgnores } from "eslint/config";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";

// D2 의존 방향(docs/design/baseline.md). flat config 는 같은 규칙의 옵션을 합치지 않고 덮어쓰므로
// 폴더마다 금지 목록 전체를 restrict() 로 조립한다.
const deny = (regex, message) => ({ regex, message });
const PROTOTYPE = deny("(^|/)prototype(/|$)", "prototype/ 은 import 금지 — 모양은 손으로 옮겨 다시 쓴다(D2).");
const FEATURE_INTERNAL = deny(
  "(^|/)features/[^/]+/(?!index(\\.tsx?)?$)",
  "다른 feature 는 그 폴더의 index.ts 로만 import 한다(D2).",
);
const TAURI = deny("^@tauri-apps/", "@tauri-apps/* 는 ipc/ 에서만 쓴다(D2).");
const restrict = (...patterns) => ({
  "no-restricted-imports": ["error", { patterns: [PROTOTYPE, FEATURE_INTERNAL, ...patterns] }],
});

export default defineConfig(
  globalIgnores(["dist", "src-tauri", "node_modules"]),
  tseslint.configs.recommended,
  reactHooks.configs.flat.recommended,
  { files: ["**/*.{ts,tsx}"], rules: restrict() },
  // D6-1: 빈 catch 금지, 화면 로그는 ipc 의 log 헬퍼로만(테스트 판정은 vitest 기본 include 패턴).
  { rules: { "no-empty": "error" } },
  { ignores: ["**/*.{test,spec}.?(c|m)[jt]s?(x)"], rules: { "no-console": "error" } },
  { files: ["src/{features,shell}/**/*.{ts,tsx}"], rules: restrict(TAURI) },
  {
    // shortcut: features/<x>/ 바로 아래 파일만 형제 feature 내부 상대 경로(../y/z)를 잡는다, feature 안 하위 폴더가 생기면 다시 본다.
    files: ["src/features/*/*.{ts,tsx}"],
    rules: restrict(
      TAURI,
      deny("^\\.\\./[^/.][^/]*/(?!index(\\.tsx?)?$)", "다른 feature 는 그 폴더의 index.ts 로만 import 한다(D2)."),
    ),
  },
  {
    files: ["src/ui/**/*.{ts,tsx}"],
    rules: restrict(TAURI, deny("(^|/)(ipc|features|shell|domain)(/|$)", "ui 는 ipc·features·shell·domain 을 import 하지 않는다(D2).")),
  },
  {
    files: ["src/domain/**/*.{ts,tsx}"],
    rules: restrict(
      deny("^react(-dom)?(/|$)", "domain 은 react 를 import 하지 않는다(D2)."),
      deny("^@tauri-apps/", "domain 은 @tauri-apps/* 를 import 하지 않는다(D2)."),
      deny("(^|/)(ui|features|ipc|shell)(/|$)", "domain 은 ui·features·ipc·shell 을 import 하지 않는다(D2)."),
    ),
  },
  {
    // render.md R1: 의존 features → canvas → domain. 레이아웃·이미지 주소는 인자로 받는다.
    files: ["src/canvas/**/*.{ts,tsx}"],
    rules: restrict(TAURI, deny("(^|/)(ipc|features|shell)(/|$)", "canvas 는 ipc·features·shell 을 import 하지 않는다(R1).")),
  },
  {
    files: ["src/ipc/**/*.{ts,tsx}"],
    rules: restrict(
      deny("^react(-dom)?(/|$)", "ipc 는 react 를 import 하지 않는다(D2)."),
      deny("(^|/)(features|shell|ui)(/|$)", "ipc 는 features·shell·ui 를 import 하지 않는다(D2)."),
    ),
  },
);
