# app/src/ui — 공통 화면 부품

역할: 여러 화면이 쓰는 표시 부품·스타일 토큰·메시지 포맷·화면 언어 상태·날짜/숫자 표기·창 포커스 가두기·메뉴 단추. 업무 규칙과 백엔드 호출이 없다.
설계: docs/design/baseline.md D2·D6 · docs/design/ui.md(색·글꼴·크기·그림자·`### English` 용어표·`v0.2.0 화면 배치`) · docs/design/connect.md V-10(테마) · 화면 언어 F14 · 분할안 docs/nav-drafts/s55b-structure.md · 정리 docs/nav-drafts/s56-review.md §6 · v0.2.0 공용 부품 자리 docs/nav-drafts/s8-structure.md §11-1(AI 패널·입력 카드는 이 폴더, 2026-12-17 사용자 확정)

공개 진입점
- `tokens.css`(색·글꼴·간격·그림자 CSS 변수 — 값의 원천은 docs/design/ui.md. `:root` = 다크, `[data-theme="light"]` = 라이트 한 벌 + `color-scheme: light`, `--chat-font` = `data-chat-font` small 13·medium 14·large 16px, `--shadow-pop` 팝업 그림자(다크 0.4·라이트 0.16 — 라이트 값 실기 미확인), `--shadow-card` AI 입력 카드 그림자(다크 0.24·라이트 0.06), `--well` 편집기 캔버스 둘레 면. ui.md 의 `--raise` 는 코드 이름 `--hover`) · `global.css`(tokens.css 를 import, 제목·링크·포커스 선·컨트롤 글꼴 바탕, 전역 `.vh` = 화면에선 감추고 읽기 프로그램엔 읽히는 클래스 — live 영역용, `display:none` 대신)
- `nav.ts` — `ScreenId` · `ScreenProps {title, projectId?, navigate(to, projectId?), openSettings?(section: "skills")}`(shell 이 모든 화면에 넘기는 전환 계약, features 는 shell 대신 이것만 안다. openSettings 는 설정 창을 그 절로 엶 — 생성·편집기의 스킬 초과 안내가 씀)
- `Icon` — `<Icon name="home" />`. 탭 줄 7개 이름은 `ScreenId` 와 같고 나머지는 up·down·plus·close·warning·right·dots·info·book·chevron-down·stop·fold·panel·sync·undo·bold·check·spark(25개, dots 는 가로 점 셋, spark 는 generate 와 같은 모양, stop 만 칠함). 늘 `aria-hidden` 이라 아이콘만 있는 버튼에는 `aria-label`
- `useMenuButton(busy)` + `Menu.module.css` — 단추 + 메뉴 훅(`wrapProps`·`buttonProps`·`menuProps`·`pick`): ↑↓ 순환·Enter 고름·Esc 는 메뉴만 닫고 단추로 포커스·Tab·바깥 누르기는 닫기만·busy 면 안 열림. 단추 아래 공간(`window.innerHeight` 기준)이 메뉴 높이보다 작으면 `.up` 으로 위로 열림(스크롤 상자 끝에서 잘릴 수 있음 — 실기에서 보이면 가까운 스크롤 조상 기준으로). 스킬 가져오기·스킬 행 더 보기가 씀
- `messages.ts` — 화면 언어 `Language = "ko" | "en"`(기본 ko)·`getLanguage`·`setLanguage`(값이 바뀔 때만 구독자에 알림, shell 이 부름)·`useLanguage`(useSyncExternalStore). `format(code, params)`: 현재 언어 카탈로그 → 없으면 ko → 둘 다 없으면 코드 그대로(Rust `error::text_in` 과 같은 규칙, 키는 `Object.hasOwn`), `{name}` 치환(재치환 없음). 키 param 6개(provider·status·field·example·card·detail)의 값이 카탈로그 `L_` 키면 현재 언어 문구로 바꾸고 그 안 `{x}` 는 원래 params 값으로 한 번만 채움(원문 값은 그대로 보임 — 백엔드는 화면에 보일 field 를 `L_FIELD_*` 로) · `E_IMAGE_PIXELS.limit` 가 숫자면 `pixelsText` · `formatError({code, params})` → `코드: 문구` · DEV 경고 글은 영문
- `format.ts` — 화면 언어를 따름(F14): `formatDateTime(rfc3339)` → ko `2026. 12. 15. 오후 3:04`·en `Dec 15, 2026, 3:04 PM`(오프셋 버리고 UTC 로 조립해 `timeZone:"UTC"` — 시간대 변환 없음, ko 오전·오후는 `L_FMT_AM`·`L_FMT_PM` 으로 직접 채움, 깨진 값은 원문 앞 16자) · `formatTime(Date)` 이 컴퓨터 시각 시:분 · `formatCount(n)` 읽기용 쉼표 · `pixelsText(n)` ko 만 단위(`4천만`, 단위 글자 `L_FMT_TEN_THOUSAND`·`L_FMT_THOUSAND`·`L_FMT_HUNDRED`)·en 쉼표. 해상도·좌표·입력값·퍼센트·오류 한계 숫자엔 쉼표를 쓰지 않는다
- `focusTrap.ts` — `useFocusTrap(ref, onEscape)`: 열린 창이 여럿이면 문서 순서로 맨 안쪽 하나만 Tab 가두기(input·textarea·select·button·tabindex≥0)·Esc → onEscape(맨 안쪽만). Modal·SettingsWindow 가 씀 — 창을 새로 만들면 이것으로
- `Modal` — `{title, onClose, children, testId, wide?}`. 열면 첫 input·button 으로 포커스(입력칸이면 select), `useFocusTrap` 으로 Tab·Esc(Esc 는 맨 안쪽 창만 닫힘), 닫히면 연 요소로 포커스. `wide` = 560px·높이 넘치면 스크롤(스킬 폼·붙여넣기·링크 창). 제목 id 는 useId. projects·editor(ReapplyDialog·EditConfirm·SaveTemplateDialog)·settings(확인창·스킬 폼)가 씀. 배경에 z-index 없음 — 캔버스 선택 테두리가 비치는 문제는 열린 항목
- `NoProject` — 열린 프로젝트 없이 편집·출력에 들어갔을 때 안내(T1.10) · `Placeholder` — 아직 구현 안 된 화면 자리(제목 + `I_PLACEHOLDER` 문구)
- index 파일 없음 — 파일마다 직접 import(`../../ui/Modal`). Button·Field 등은 두 화면 이상에서 쓰일 때만 여기로 올린다
규칙
- 컴포넌트 스타일은 CSS Modules(`*.module.css`), 값은 tokens.css 변수(두 테마 모두 같은 변수 이름). 입력칸 테두리 `--field`, 포커스 선 `--acc-text`, 대화상자 모서리 `--radius-lg`, 팝업 그림자 `--shadow-pop`, 카드 그림자 `--shadow-card`, 캔버스 둘레 `--well`(rgba·색 값 직접 금지)
- 라이트 테마 대비: 면(`--bg`·`--panel`) 위는 최소 기준 통과. `--hover` 면 위 `--ok` 글자(3.96)·입력칸 경계(2.89)는 미달이라 그 조합을 새로 쓰지 않는다
- 대화 글자는 `var(--chat-font)` 로(대화창 적용은 F9)
- 문구를 컴포넌트에 하드코딩하지 않는다(오류·안내는 카탈로그 키로, 운영 코드 한글 리터럴 0 — `src/test/hangulLiterals.test.ts` T14.9 가 막음). 새 키는 ko·en 두 파일에 같은 자리로(T14.1 이 막음). 언어가 바뀌어도 맞게 나오도록 완성 문장 대신 `{code, params}` 를 상태에 두고 그릴 때 format
- `format.ts`↔`messages.ts` 는 서로 함수 안에서만 부른다(최상위 평가에서 쓰지 않음 — 순환 import)
의존
- 허용: `react`, `../../shared/messages.ko.json`, `../../shared/messages.en.json`
- 금지: `@tauri-apps/*`, `ipc`, `features`, `shell`, `domain`, `prototype/`
테스트: `npm test -- ui` — 카탈로그 키 누락·자리표시 치환·키 param 해석·pixelsText 표·아이콘 25개(spark = generate 모양·stop 만 칠함)·메뉴 위/아래 열기(useMenuButton.test)·focusTrap(맨 안쪽 창만·textarea·select)·Modal(포커스·select·Tab·Esc·복귀·wide) · `tokens.test.ts` 새 토큰 두 테마 값이 ui.md 와 같음(T21.4, `vite.config.ts` `test.css.include` 한 줄에 기댐 — tokens.css `?raw` 만 살림) · format 두 언어(정확한 글자 대신 구성 단언, T14.4)·깨진 날짜 · 화면 언어 전환·en 에 없는 키 ko 대체(`vi.mock` 카탈로그 사본)·구독 재렌더 · `catalogs.test.ts` 두 문구 파일 키·자리표시·순서·en 한글 0(T14.1). 시험 기본 언어는 `test/setup.ts` 가 시험마다 ko 로 되돌림(OS 언어도 `ko-KR`). T14.9 스캔(`src/test/hangulLiterals.test.ts`, 시험 전용 스캐너 `src/test/literalScan.ts` — 주석·시험·`#[cfg(test)]`·로그 매크로·`with_cause`·속성 제외, 허용 = jobs/prompt.rs·edit_prompt.rs·skill_block.rs)
