# app/src/features/fontPick — 폰트 고르기 (F20, 편집기·프리셋 공용)
역할: 편집기(속성 패널·도구 줄 빠른 서식)와 프리셋(브랜드 킷 제목·본문)이 함께 쓰는 폰트 고르기 칸 — 묶음(내장 → 내 폰트 → PC 폰트)·검색·PC 목록 새로 읽기·라이선스 줄·`내 폰트` 업로드·삭제·PC 폰트 복사 시점 도우미. 폰트 목록 표시·고르기 규칙이 바뀔 때 수정된다
설계: docs/spec/v020.md F20(묶음 순서·한글 위·검색·열 때마다 다시 읽기·`새로 고침`·복사 시점·`내 폰트` 안 업로드·삭제, 2026-12-17 사용자 확정)·F11(업로드 규칙 그대로) · docs/nav-drafts/s8-structure.md §4·§7 P8~P10 · docs/design/ui.md · 모양 참고 prototype/v2-presets.html·v2-editor-a.html(손으로 다시 씀)
공개 진입점(`index.ts` 만): `FontPicker`(값 `FontPick` = 패밀리+굵기(+PC 면 `pcId`), `families`(내장·내 폰트 목록은 부르는 쪽이 줌), `onChange`·`onFontsChanged`(업로드·삭제 뒤 부르는 쪽이 목록 다시 읽기), `disabled`) · `ensureCopied(pick)`(PC 고름을 실제로 쓰는 순간 `fonts.copyPc` → `내 폰트` FontRef — 편집기 = 요소에 적용할 때, 브랜드 킷 = 저장할 때. 잠금·다시 읽기는 부르는 쪽)
의존
- 들어오는 것: presets(FontField·BrandKit·PresetForm)·editor(PropsPanel·EditorToolbar) — index 로만
- 나가는 것: ipc(`fonts` — upload·remove·listPc·copyPc·asAppError), ui(messages·Icon), domain(FontRef 타입)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일(presets·editor 를 모름 — 순환), `shell`, `prototype/`, 폰트 파일 경로 다루기(백엔드 id 만)
| 파일 | 역할 |
|---|---|
| FontPicker.tsx · FontPicker.module.css | 고르기 칸(`.wrap` flex:1 — 놓인 칸 폭을 채움, flex 줄에서는 부르는 쪽이 폭을 정함)·팝업(fixed, 창 안 자리 잡은 뒤 검색칸 포커스)·묶음 3개·검색·`새로 고침`·라이선스 줄 `I_FONT_LICENSE`·없는 폰트 `(없음)` `L_FONT_MISSING`·`disabled` 는 aria-disabled · `Row` 타입 |
| popPlace.ts | 팝업 자리 순수 함수(트리거 왼쪽 맞춤, 창 오른쪽 넘으면 안으로, 아래 모자라고 위가 넓으면 위로, 높이 상한 min(448, 창 60%)). 시험은 FontPicker.test 안 |
| MyFonts.tsx(+test) | `내 폰트` 묶음 안 업로드(덮어쓰기 확인·라이선스 안내)·업로드 폰트 삭제, 끝나면 `onChanged` |
| usePcFonts.ts · pcCopy.ts(+test) | PC 목록 훅(열 때마다 다시 읽고 읽는 동안 앞 목록, 실패는 PC 묶음 없이) / 복사 시점 도우미 `ensureCopied`(PC 아니면 그대로) |
규칙
- 문구는 카탈로그 키만(`L_FONT_*`·`I_FONT_LICENSE`), 한글 리터럴 0
- 순서·거르기는 백엔드가 이미 함(한글 위·이름순·겹침 제외) — 화면은 받은 순서 그대로. 내 폰트와 겹치는 PC 줄은 복사 직후 다시 읽은 목록에서 빠짐
- 폰트 이름 미리 보기(그 폰트 모양)는 v0.2.0 에 없음(2026-12-17 사용자 확정). 복사 오류 `file` 은 hex id — 화면 안내는 패밀리 이름으로
- 팝업은 포털 없이 같은 DOM 자리(바깥 누르기·blur·키보드 그대로). 조상에 transform·filter 를 두면 fixed 기준이 바뀌니 주의
테스트: `npm test -- features/fontPick` (Vitest, ipc 모의) — T20.6(검색·묶음 순서·라이선스 줄·새로 고침)·팝업 자리(popPlace)·내 폰트 업로드·삭제(MyFonts.test)·복사 시점(pcCopy.test)
