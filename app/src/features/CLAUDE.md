# app/src/features — 화면별 기능

역할: 화면 하나 = 폴더 하나. `home`(F1 첫 화면) · `projects`(F10) · `presets`(F3) · `generate`(F4·F5·F6·F19) · `editor`(F7·F8) · `export`(F9) · `settings`(F2·F12·F13·F22 설정 창·AI 고르기·배지·사용량) · `fontPick`(F20 폰트 고르기·내 폰트 — 화면이 아닌 공용 부품 폴더). 하위 폴더는 해당 F 착수 때 생성(그 전엔 shell 이 Placeholder).
설계: docs/design/baseline.md D2 · 명세 docs/spec/popeditor.md·v020.md · 목업 prototype/v2-<화면>.html(참고만)

공개 진입점
- 각 폴더 `index.ts` 가 화면 컴포넌트(+ 다른 화면이 쓸 부품, 예 settings 의 ConnBadge·AiPick·connChoice 규칙·providerError, generate 의 FailPanel, projects 의 ProjectThumb, fontPick 의 FontPicker·useFonts·ensureCopied)만 export

규칙
- 입력 검증(범위·형식)은 화면에서 즉시 하고 같은 규칙을 백엔드도 검사(백엔드가 최종)
- 오류 표시는 `ui/messages.format(code, params)` — 문구 하드코딩 금지
- 목업의 요소 id(#prompt 등)는 테스트 선택자로 `data-testid` 에 옮겨 쓸 수 있다
- 시안 그림은 canvas(DesignView·useLayouts·useFontDeps)로만 — design 참조 고정, 레이아웃 fetch 는 `ipc fonts.layout`, 주소는 `ipc assetUrl`
- feature 끼리 서로 import 하면 순환 금지(settings·fontPick 은 다른 feature 를 import 하지 않음)
- 다른 feature 부품의 내부 DOM 에 기대는 CSS 선택자 금지 — 모양이 필요하면 그 부품에 prop 을 둔다
- AI 패널(시안 생성·편집기 왼쪽)은 ui `AiPanel`·`PromptCard` 를 함께 쓴다. 묶음 제목 16(ui.md)

의존
- 허용: `ipc`, `ui`, `domain`, `canvas`, 다른 feature 의 `index.ts`
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일(`features/x/y`), `shell`, `prototype/`

테스트: `npm test -- features/<화면>` (Vitest, ipc 모의)
