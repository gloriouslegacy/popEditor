# app/src/ui — 공통 화면 부품

역할: 여러 화면이 쓰는 표시 부품·스타일 토큰·메시지 포맷·화면 언어 상태·날짜/숫자 표기·창 포커스 가두기·메뉴 단추·AI 패널 틀·입력 카드·상태줄 자리. 업무 규칙과 백엔드 호출이 없다.
설계: docs/design/baseline.md D2·D6 · docs/design/ui.md(색·글꼴·크기·그림자·`### English` 용어표·`v0.2.0`·`v0.3.0 화면 배치`) · docs/design/connect.md V-10(테마) · 화면 언어 F14 · docs/nav-drafts/s55b-structure.md · s56-review.md §6 · s8-structure.md §11-1(AI 패널·입력 카드는 이 폴더, 2026-12-17 사용자 확정) · s9-structure.md §1(상태줄 자리) · docs/spec/v020.md F21(T21.3·T21.7·T21.8)

공개 진입점
- `tokens.css`(색·글꼴·간격·그림자 CSS 변수 — 값의 원천은 docs/design/ui.md. `:root` = 다크, `[data-theme="light"]` = 라이트 한 벌 + `color-scheme: light`, `--chat-font` = `data-chat-font` small 13·medium 14·large 16px, `--shadow-pop` 팝업 그림자, `--shadow-card` AI 입력 카드 그림자, `--well` 편집기 캔버스 둘레 면. ui.md 의 `--raise` 는 코드 이름 `--hover`) · `global.css`(tokens.css 를 import, 제목·링크·포커스 선·컨트롤 글꼴 바탕, 전역 `.vh` = 화면에선 감추고 읽기 프로그램엔 읽히는 클래스)
- `nav.ts` — `ScreenId` · `ScreenProps {title, projectId?, navigate(to, projectId?), openSettings?(section: "skills")}`(shell 이 모든 화면에 넘기는 전환 계약)
- `Icon` — `<Icon name="home" />`. 탭 줄 7개 이름은 `ScreenId` 와 같고 나머지는 up·down·plus·minus·close·warning·right·dots·info·book·chevron-down·stop·fold·panel·sync·undo·bold·check·spark·search·align-left·align-center·align-right(30개, stop 만 칠함). 늘 `aria-hidden` 이라 아이콘만 있는 버튼에는 `aria-label`
- `useMenuButton(busy)` + `Menu.module.css` — 단추 + 메뉴 훅(`wrapProps`·`buttonProps`·`menuProps`·`pick`): ↑↓ 순환(`[role^=menuitem]`, aria-disabled 항목은 지나감)·Enter 고름·Esc 는 메뉴만 닫고 단추로 포커스·Tab·바깥 누르기는 닫기만·busy 면 안 열림. 아래 공간이 메뉴 높이보다 작으면 `.up` 으로 위로 열림. 구독·키 카드 `⋯`·프로젝트 카드 `⋯`·스킬 가져오기·연결·모델 메뉴·첨부 `+` 가 씀
- `AiPanel`(+module.css) — 왼쪽 AI 패널 틀(F21, 편집기 ChatPane·시안 생성 GenerateForm 이 씀): 머리(아이콘·`h2` 제목·접기 단추 `aria-expanded`·`aria-controls`) + 내용(`children` 본문만 스크롤 · `footer` 맨 아래 고정). 접힘은 컴포넌트 메모리, 접으면 내용을 `hidden`(입력 글 유지)·제목 `.vh`. 폭 300/접힘 48 은 이 CSS 에
- `PromptCard`(+module.css) — AI 입력 카드(F21): `top`(스킬 칩)·textarea(나머지 props·`ref` 그대로, 글자 `--chat-font`)·`left`·`max` 면 `n/max`·오른쪽 단추 하나(보내기 `onSend`·`sendLabel`·`canSend` ↔ `busy` 면 멈춤 `onStop`·`stopLabel` — 같은 요소라 포커스 유지, 선택 `actionRef`). 키: 받은 onKeyDown 먼저 → `defaultPrevented`·Shift+Enter·조합 중은 그냥 둠 → Enter 는 줄바꿈을 막고 보낼 수 있으면 보냄
- `messages.ts` — 화면 언어 `Language = "ko" | "en"`(기본 ko)·`getLanguage`·`setLanguage`·`useLanguage`. `format(code, params)`: 현재 언어 카탈로그 → 없으면 ko → 둘 다 없으면 코드 그대로, `{name}` 치환(재치환 없음). 키 param 6개(provider·status·field·example·card·detail)의 값이 카탈로그 `L_` 키면 현재 언어 문구로 바꾸고 그 안 `{x}` 는 원래 params 로 한 번만 · `E_IMAGE_PIXELS.limit` 가 숫자면 `pixelsText` · `formatError({code, params})` → `코드: 문구`
- `format.ts` — 화면 언어를 따름(F14): `formatDateTime(rfc3339)`(UTC 로 조립, 시간대 변환 없음, 깨진 값은 원문 앞 16자) · `formatTime(Date)` · `formatCount(n)` 읽기용 쉼표 · `pixelsText(n)` ko 만 단위·en 쉼표. 해상도·좌표·입력값·퍼센트·오류 한계 숫자엔 쉼표를 쓰지 않는다
- `focusTrap.ts` — `useFocusTrap(ref, onEscape)`: 열린 창이 여럿이면 맨 안쪽 하나만 Tab 가두기·Esc → onEscape. 첫·끝 대상은 Tab 이 닿는 것만(`tabbable` — tabindex 음수·`hidden` 속성(조상 포함)·`type=hidden`·안 고른 라디오 뺌. CSS 로만 숨긴 요소는 못 거름). Modal·SettingsWindow 가 씀
- `Modal` — `{title, onClose, children, testId, wide?}`. 열면 첫 input·button 으로 포커스, `useFocusTrap` 으로 Tab·Esc, 닫히면 연 요소로 포커스. `wide` = 560px·넘치면 스크롤. 배경에 z-index 없음 — 캔버스 선택 테두리가 비치는 문제는 열린 항목
- `statusSlot.tsx` — 상태줄 자리 계약(v030): `StatusSlots`(shell AppFrame 이 감쌈)·`useStatusTarget(side)`(StatusBar 가 자리 요소 등록)·`<StatusSlot side="left"|"right">`(화면이 내용을 portal — 왼쪽은 저장 상태 뒤, 오른쪽은 배지 앞, 화면이 내려가면 같이 사라짐)·타입 `StatusSide`
- `NoProject` — 열린 프로젝트 없이 편집·출력에 들어갔을 때 안내(T1.10) · `Placeholder` — 아직 구현 안 된 화면 자리. index 파일 없음 — 파일마다 직접 import. Button·Field 등은 두 화면 이상에서 쓰일 때만 여기로
규칙
- 컴포넌트 스타일은 CSS Modules(`*.module.css`), 값은 tokens.css 변수(두 테마 같은 이름). 입력칸 테두리 `--field`, 포커스 선 `--acc-text`, 대화상자 모서리 `--radius-lg`, 팝업 그림자 `--shadow-pop`, 카드 그림자 `--shadow-card`, 캔버스 둘레 `--well`(rgba·색 값 직접 금지). 글자 크기 12 보조·14 본문·16 묶음 제목(`--font-size-lg`)·20 화면 제목
- 라이트 테마 대비: 면(`--bg`·`--panel`) 위는 최소 기준 통과. `--hover` 면 위 `--ok` 글자(3.96)·입력칸 경계(2.89)는 미달이라 그 조합을 새로 쓰지 않는다. `--dim` 글자 대비는 값으로 잰 적 없음[모름]
- 문구를 컴포넌트에 하드코딩하지 않는다(카탈로그 키, 운영 코드 한글 리터럴 0 — T14.9). 새 키는 ko·en 두 파일에 같은 자리로(T14.1). 완성 문장 대신 `{code, params}` 를 상태에 두고 그릴 때 format
- `format.ts`↔`messages.ts` 는 서로 함수 안에서만 부른다(최상위 평가에서 쓰지 않음 — 순환 import)
의존
- 허용: `react`·`react-dom`(createPortal — statusSlot), `../../shared/messages.ko.json`, `../../shared/messages.en.json`
- 금지: `@tauri-apps/*`, `ipc`, `features`, `shell`, `domain`, `prototype/`
테스트: `npm test -- ui` — 카탈로그 키 누락·자리표시 치환·키 param 해석·pixelsText·아이콘 30개·statusSlot.test·메뉴 위/아래 열기·aria-disabled 건너뜀·focusTrap·Modal · AiPanel(T21.7) · PromptCard(T21.8·actionRef) · `tokens.test.ts`(T21.4) · format 두 언어(T14.4) · 언어 전환·en 없는 키 ko 대체 · `catalogs.test.ts`(T14.1). 시험 기본 언어는 `test/setup.ts` 가 시험마다 ko 로. T14.9 스캔 `src/test/hangulLiterals.test.ts` · 화면별 키보드 순회 T21.3 은 `src/test/keyboard.test.tsx`
