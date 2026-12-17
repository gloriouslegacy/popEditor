# app/src/features/editor — 편집 화면 (F7 AI 대화 수정 · F8 직접 편집 · v0.3.0 F23 확대·F24 정렬·F29 이미지 칸)
역할: 열린 프로젝트 시안의 직접 편집·AI 대화 수정(스킬 칩 포함)·되돌리기·최신 프리셋 재적용·내 템플릿 저장·자동 저장·확대·출력 화면으로 이동. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F7·F8·F9(출력 버튼)·F10·F12·F13·F14·F15 · docs/spec/v020.md F20·F21(편집기 A안)·F22 · docs/spec/v030.md F23·F24·F29 · docs/design/connect.md V-10 · docs/nav-drafts/s5-structure.md · s56-structure.md §4·§5 · s6-structure.md §4-2 · s8-structure.md VE1~VE5 · s9-structure.md §1·§2·§5 · docs/design/design-format.md F7 · docs/design/ui.md(`v0.2.0`·`v0.3.0 화면 배치`) · 모양 참고 prototype/v2-editor-a.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject), `SaveStatus`(shell 상태줄 왼쪽)
의존
- 나가는 것: ipc(projects·jobs·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·settings(index: useAiOverview·useGeneral·AiPick·requestChoice·providerError·refreshUsageOf · 스킬 `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`)·generate(index: FailPanel)·fontPick(index: FontPicker·ensureCopied)·ui(AiPanel·PromptCard·Modal·Icon·messages·format·statusSlot·nav `ScreenProps.openSettings`)·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·내부 DOM 에 닿는 CSS 선택자, prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx · useEditorDialogs.ts · Editor.module.css | 3단 배치(왼쪽 AI 패널 열 `auto` · 가운데 캔버스 칸 `.stage` `overflow:auto`·자식 `margin:auto`(넘치면 앞쪽부터 스크롤)·바탕 `--well` · 오른쪽 `편집` 패널 300 = `<aside aria-label={L_EDITOR_SIDE}>`)·폰트 목록(`listSeq`)·`reloadFonts`·PC 폰트 복사 잠금 한 벌(`FontLock`)·확인창·알림 줄. 상태줄: 왼쪽 `요소 {n}개`(L_EDITOR_ELEMENTS, reducer design 기준) · 오른쪽 ZoomBar(ui `StatusSlot`) |
| useZoom.ts · ZoomBar.tsx · Zoom.module.css · zoomRules.ts(+test) | 맞춤 배율(칸 크기 바뀌면 다시 잼)·손 배율(%, 있으면 유지, `맞춤` 이 지움)·배율 바뀔 때 보이던 가운데 유지. Workspace 메모리만(저장 안 함, 다시 열면 맞춤) / `role=group L_ZOOM`: − · range 10~200(`aria-valuetext` n%) · + · `<output>n%` · `맞춤` / 순수 규칙 `ZOOM_MIN=10`·`ZOOM_MAX=200`(파일 상수 — limits 아님, 메인 결정)·`shown`·`step`(표시 값 기준 ±10)·`slider`·`fromSlider` |
| EditorToolbar.tsx · AlignButtons.tsx | 도구 줄(높이 40): 이름 → 프리셋 → 다시 적용 → 되돌리기 → 빠른 서식(글자 요소만, 아니면 자리째 숨김: FontPicker 136·크기·`굵게` 400↔700 → 정렬 3단추 `role=group L_ALIGN`·`aria-pressed`·setProp `align` — 폰트 복사 중만 꺼짐, AI 작업 중 켜짐) → `편집` 토글 → 내 템플릿 저장 → 주 버튼 `출력` |
| useProject.ts | projects.open·history 불러오기(늦은 응답 버림, id 바뀌면 초기화)·canUndo·autosave 반환. `run`·`saveNow` 는 한 줄로 세워 겹치지 않음 |
| useEditor.ts · editorState.ts · fieldRules.ts · fitHeight.ts · geometry.ts | 시안 상태 reducer(rev·reset·선택)·칸 범위 규칙(E_RANGE·E_FORMAT, `align` 값 칸)·넘치는 글자 높이 자동 확장·좌표 변환 |
| Stage.tsx · useStagePointer.ts · Stage.module.css | 캔버스·선택 테두리·끌기(배율로 나눠 정수 — 어느 배율에서도 같은 값, 범위 끝 붙임)·안전 여백 표시 |
| PropsPanel.tsx · FontFields.tsx · LayersList.tsx · Panels.module.css | 속성 묶음 텍스트 → 위치·크기 → 글자 → 색, 이미지 칸 끝(`L_FIELD_AI_NOTE` + 자리표시·보조 글 `aria-describedby`, F29) · FontFields: `useFontApply(…, lock)`(PC 폰트 `ensureCopied` → 다시 읽기 → `font` 칸만)·`FontLock`·폰트 칸 / 요소 목록 머리 `요소` + `L_LAYERS_COUNT` |
| ChatColumn.tsx · ChatPane.tsx · ChatComposer.tsx · EditProgress.tsx · Chat.module.css | ui `AiPanel` 안: 소개·제안 3개·`/ 스킬 불러오기`·대화 기록 / 맨 아래 `PromptCard`(첨부 없음, Enter 보냄, 작업 중 `취소`) + `AiPick`(마지막 사용 연결 → 기본 AI, 자동 없음 F22)·providerError 면 보내기 막음·실패는 FailPanel `inline`·스킬 `useSkillField("edit", …)` |
| useEditJob.ts · summary.ts | AI 수정 한 번: 보냄 → edited(그 연결 `refreshUsageOf` · rev 같으면 onApply, 다르면 확인) / 실패·취소·이탈 기록 / 변경 요약 5개+`외 n건`·`변경 없음` |
| EditConfirm.tsx · ReapplyDialog.tsx · SaveTemplateDialog.tsx | 덮어쓰기·되돌리기 확인 / 재적용 확인 / 내 템플릿 저장(`templates.save` 에 그 시점 `getLanguage()`) |
| useAutosave.ts · SaveStatus.tsx | 300ms 디바운스·maxWait 1초·세대 번호·30초 재시도·`run(action)` 직렬화·`saveNow()`·저장 시각은 `Date` 로 두고 그릴 때 `formatTime` |
규칙
- 결과 적용·되돌리기·재적용은 `autosave.run` 안에서. AI 작업 중 되돌리기·재적용·보내기·칩·출력 끔, 편집기를 떠나면 작업 취소. 입력칸·스킬 칩·빠른 서식·정렬은 작업 중에도 고칠 수 있음
- 연결 판정은 settings 의 connChoice·providerError, 스킬은 `useSkillField` 만. 고른 연결이 못 쓰게 돼도 다른 연결로 바꾸지 않는다
- 수치 한계는 domain `limits` 만(확대 10·200 만 zoomRules 상수). 문구는 카탈로그, 오류는 `formatError`. design 참조 고정
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(편집기 첨부·휠/핀치 확대 없음). 확대·정렬은 v030 F23·F24 로 들어옴. `출력` = `saveNow` 뒤 `navigate("export")`, 실패면 머묾

테스트: `npm test -- features/editor` (Vitest, ipc 모의, 고정값 `ipc/overview.testkit`) — editor·state·props(T21.2·복사 중 잠금·T29.1~T29.3)·stage(T8.x)·toolbar(T21.12·T21.13·T24.1~T24.4)·zoom(T23.2~T23.4·T23.6)·zoomRules(T23.1)·status(T23.5)·panel·chat·chip(T22.x)·editJob·undo·autosave(T10.2)·T14.10·skills(T15.7·T15.8)·T20.3 · T24.5 는 Rust `projects/commands_tests.rs`
