# app/src/ui — 공통 화면 부품

역할: 여러 화면이 쓰는 표시 부품·스타일 토큰·메시지 포맷. 업무 규칙과 백엔드 호출이 없다.
설계: docs/design/baseline.md D2·D6

공개 진입점
- `tokens.css`(색·간격 CSS 변수 — 목업 shell 값을 손으로 옮김) · `global.css`(tokens.css 를 import)
- `messages.ts` — `format(code, params)`: `app/shared/messages.ko.json` 의 문구에 `{name}` 치환(재치환 없음, 키는 `Object.hasOwn` 으로 조회) · `formatError({code, params})` → `코드: 문구`
- `Placeholder` — 아직 구현 안 된 화면 자리(제목 + `I_PLACEHOLDER` 문구)
- 이후: Button·Dialog·Field 등 두 화면 이상에서 쓰일 때만 여기로 올린다

규칙
- 컴포넌트 스타일은 CSS Modules(`*.module.css`), 값은 tokens.css 변수
- 문구를 컴포넌트에 하드코딩하지 않는다(오류·안내는 카탈로그 키로)

의존
- 허용: `react`, `../../shared/messages.ko.json`
- 금지: `@tauri-apps/*`, `ipc`, `features`, `shell`, `domain`, `prototype/`

테스트: `npm test -- ui` — 카탈로그 키 누락·자리표시 치환
