# app/src/features/presets — 프리셋 관리 화면 (F3 · v0.3.0 F28 상태줄)
역할: 프리셋 목록·위 막대·절 탭·편집 묶음·브랜드 킷·미리보기·상태줄 개수/저장 알림이 바뀔 때 수정된다(폰트 고르기·업로드는 features/fontPick)
설계: 명세 F3·F14·v0.2.0 F20·F21(T21.2)·v0.3.0 F28 · docs/design/baseline.md D2 · docs/design/ui.md · s9-structure.md §1 · 목업 prototype/v2-presets.html(참고만, 손으로 다시 씀)

공개 진입점: `index.ts` → `PresetsScreen`(shell/screens.ts 등록). 다른 화면이 쓸 부품은 생길 때 index.ts 로만

의존
- 허용: `ipc`(presets·fonts·assetUrl), `ui`(format·formatError·formatTime·getLanguage·useLanguage·statusSlot·부품), `domain`(Preset·limits), `../fontPick`(FontPicker·useFonts·copyFonts — 공개 진입점만)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·내부 DOM 에 닿는 CSS 선택자, `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| PresetsScreen.tsx | 배치(왼쪽 목록 · 오른쪽 위 막대 + 폼)·`usePresets`(목록·선택(첫 항목 자동)·busy/saving 잠금·`savedAt` — 저장 뒤 목록 다시 읽기가 성공했을 때만, 화면 state 라 떠나면 비움)·`useFonts` 한 벌을 폼에 내려줌. 복제는 그때 `getLanguage()` 를 넘김 |
| PresetStatus.tsx | 상태줄 왼쪽(`StatusSlot side="left"`): `L_PRESETS_COUNT` / 저장 뒤 `I_PRESETS_SAVED_AT`(시각은 그릴 때 formatTime). 목록이 없으면(읽는 중·실패) 비움. 저장 실패는 상태줄을 바꾸지 않음 |
| PresetList.tsx · PresetList.module.css | 두 줄 목록·새 프리셋 · 빈 목록 두 줄(`I_PRESET_EMPTY`·`_HINT`) · `PresetHeading`·`PresetActions`(위 막대: 이름·크기·방향 + 삭제·복제·인라인 삭제 확인) |
| PresetForm.tsx · PresetForm.module.css · PresetTabs.module.css | 필수 prop `top(save)` 로 위 막대에 저장 단추(저장 중 `저장하는 중…`)·탭 4개(감춘 탭도 마운트 유지, 오류 탭 표시, role tablist·화살표 키)·300ms 디바운스 validate·저장 때 PC 폰트 `copyFonts`(오류는 폰트 이름·field) |
| FormFields.tsx · Group.module.css | 묶음 틀 `Group`(제목 16 + 테두리 상자)·`Row`(왼쪽 이름 112·오른쪽 값) — 크기·비디오월 분할·형식·파일 이름·폰트·안전 여백 (px)·배치 규칙. 파일명 예시 토큰 `{p}` → `L_PRESET_EXAMPLE_PROJECT` |
| presetDraft.ts | 기본값(F3)·초안 ↔ Preset·즉시 검사·field → L_FIELD_* 라벨·`errorText`·`previewOf` |
| BrandKit.tsx · BrandKit.module.css · FontField.tsx | 로고 `로고 추가`(0~5개)·색·필수 문구 `문구 추가` / 제목·본문 폰트 줄(FontPicker, 없는 폰트 `(없음)` 유지) |
| Preview.tsx | 비율·분할선(나머지는 마지막 열·행)·안전 여백·로고 위치 SVG, 외부 리소스 없음 |

규칙
- 즉시 검사는 domain limits, 저장 전 `presets.validate` 결과를 그대로 표시(백엔드가 최종). 오류 문구는 `errorText` 한 곳, 문구·라벨은 카탈로그 키
- 경고 W_* 는 저장을 막지 않는다. 비동기는 연속 클릭 가드 + 오래된 응답 무시, 확인은 인라인(브라우저 confirm 금지)
- 로고·폰트는 `assetUrl` 로만(파일 경로 금지), SVG 는 `<img>` 로만. 목업에만 있는 새 기능(DPI 숫자 칸·범위 안내 글·시안 만들기 링크)은 넣지 않음(2026-12-17 사용자 확정, 저장 상태줄은 v030 F28 로 들어옴)

테스트: `npm test -- features/presets` — presets.test(T21.2 묶음 순서·`저장하는 중…`)·PresetForm.test(탭 접근성)·PresetList.test(빈 목록 두 줄)·BrandKit.test(FontPicker·저장 때 복사)·status.test(T28.1~T28.3 ko·en, 새 프리셋 개수 순서) · 파일명 예시 ko·en(T14.5)·복제 language(T14.10)
