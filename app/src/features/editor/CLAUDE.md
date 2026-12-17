# app/src/features/editor — 편집 화면 (F7 AI 대화 수정 · F8 직접 편집)
역할: 열린 프로젝트 시안의 직접 편집·AI 대화 수정(스킬 칩 포함)·되돌리기·최신 프리셋 재적용·내 템플릿 저장·자동 저장·출력 화면으로 이동. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F7·F8·F9(출력 버튼)·F10·F12·F13·F14·F15 · docs/spec/v020.md F20(폰트)·F21(편집기 A안, T21.2·T21.7·T21.8·T21.12·T21.13)·F22(자동 없음) · docs/design/connect.md V-10 · docs/nav-drafts/s5-structure.md · s56-structure.md §4·§5 · s6-structure.md §4-2 · s8-structure.md VE1~VE5 · docs/design/design-format.md F7 · docs/design/ui.md(`v0.2.0 화면 배치` 편집기) · 모양 참고 prototype/v2-editor-a.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject), `SaveStatus`(shell 상태줄 왼쪽)
의존
- 나가는 것: ipc(projects·jobs·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·settings(index: useAiOverview·useGeneral·AiPick·requestChoice·providerError·refreshUsageOf · 스킬 `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`)·generate(index: FailPanel)·fontPick(index: FontPicker·ensureCopied)·ui(AiPanel·PromptCard·Modal·Icon·messages·format·nav `ScreenProps.openSettings`)·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·내부 DOM 에 닿는 CSS 선택자, prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx · useEditorDialogs.ts · Editor.module.css | 3단 배치(왼쪽 AI 패널 열 `auto`(300/접힘 48) · 가운데 캔버스 바탕 `--well` · 오른쪽 `편집` 패널 300 = `<aside aria-label={L_EDITOR_SIDE}>`, 요소 목록 위·속성 아래, 접힘은 메모리만)·폰트 목록(`listSeq` 로 마지막 응답만)·`reloadFonts` = canvas `deps.reload`·PC 폰트 복사 잠금 한 벌(`FontLock`, EditorBody — 도구 줄·속성 패널 공유)·확인창 상태·알림 줄 |
| EditorToolbar.tsx | 도구 줄(높이 40): 이름 → 프리셋 → 다시 적용(sync) → 되돌리기(undo) → 빠른 서식(글자 요소만: FontPicker 136·크기·`굵게` 400↔700(그 패밀리에 400·700 둘 다 있을 때만, 꺼지면 title 에 빠진 굵기), 검사는 `checkField`, 값이 바뀌면 오류 지움) → `편집` 토글(aria-pressed·aria-controls) → 내 템플릿 저장 → 주 버튼 `출력` |
| useProject.ts | projects.open·history 불러오기(늦은 응답 버림, id 바뀌면 초기화)·canUndo·autosave 반환. `run`·`saveNow` 는 한 줄로 세워 겹치지 않음 |
| useEditor.ts · editorState.ts · fieldRules.ts · fitHeight.ts · geometry.ts | 시안 상태 reducer(rev·reset·선택)·칸 범위 규칙(E_RANGE·E_FORMAT)·넘치는 글자 높이 자동 확장·좌표 변환 |
| Stage.tsx · useStagePointer.ts · Stage.module.css | 캔버스·선택 테두리·끌기(배율로 나눠 정수, 범위 끝 붙임)·안전 여백 표시 |
| PropsPanel.tsx · LayersList.tsx · Panels.module.css | 속성 묶음 텍스트 → 위치·크기 → 글자(글자 요소만) → 색, 이미지 설명 끝 · `useFontApply(…, lock)`(PC 폰트 `ensureCopied` → 목록 다시 읽기 → 요소 id 로 `font` 칸만 적용 — 그 사이 바꾼 다른 값 유지. 복사 중 두 곳의 폰트·굵기·크기 칸 끔) / 요소 목록 머리 `요소` + `L_LAYERS_COUNT`(192 넘으면 스크롤). PropsPanel 322줄 — 더하기 전에 useFontApply 를 뗌 |
| ChatColumn.tsx · ChatPane.tsx · ChatComposer.tsx · EditProgress.tsx · Chat.module.css | ui `AiPanel` 안: 소개 제목·두 줄·제안 3개(누르면 입력칸만 채움)·`/ 스킬 불러오기`·대화 기록 / 맨 아래 `PromptCard`(첨부 없음, Enter 보냄·Shift+Enter 줄바꿈, 작업 중 같은 단추가 `취소`) + 카드 아래 `AiPick`(마지막 사용 연결 → 없으면 기본 AI, 없으면 기본 AI 없음 안내 + 설정 열기, 자동 없음 F22)·providerError 면 보내기 막음·실패는 FailPanel `inline`·입력칸 `spellCheck`=일반 항목·글자 `var(--chat-font)`·덮어쓰기 확인. 스킬: `useSkillField("edit", …)` 팝업(`up`)·칩 줄·`SkillOverAlert` / EditProgress 는 경과 초만. 기록 스크롤은 AiPanel 본문 구조에 기댐(받아들임) |
| useEditJob.ts · summary.ts | AI 수정 한 번: 보냄(칩 있을 때만 `skills`) → edited(그 연결 `refreshUsageOf` · rev 같으면 onApply, 다르면 확인) / 실패·취소·이탈·적용 안 함 기록 / 변경 요약 5개+`외 n건`·`변경 없음`. 문장·칩은 적용 성공 때만 지움, 재시도는 마지막 보낸 칩 |
| EditConfirm.tsx · ReapplyDialog.tsx · SaveTemplateDialog.tsx | 덮어쓰기·되돌리기 확인(제목 `L_EDIT_UNDO_TITLE`) / 재적용 확인 / 내 템플릿 저장(`templates.save` 에 그 시점 `getLanguage()`) |
| useAutosave.ts · SaveStatus.tsx | 300ms 디바운스·maxWait 1초·세대 번호·30초 재시도·`run(action)` 직렬화·`saveNow()`·저장 시각은 `Date` 로 두고 그릴 때 `formatTime` |

규칙
- 결과 적용·되돌리기·재적용은 `autosave.run` 안에서. AI 작업 중 되돌리기·재적용·보내기·칩·출력 끔, 편집기를 떠나면 작업 취소. 입력칸·스킬 칩은 작업 중에도 고칠 수 있음
- 연결 판정은 settings 의 connChoice·providerError, 스킬은 `useSkillField` 만. 고른 연결이 못 쓰게 돼도 다른 연결로 바꾸지 않는다. 마지막 사용 연결은 성공 때만 백엔드가 갱신
- 수치 한계는 domain `limits` 만. 문구는 카탈로그, 오류는 `formatError`. design 참조 고정
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(확대·축소·정렬 버튼·편집기 첨부 없음 — 2026-12-17 사용자 확정). `출력` = `saveNow` 뒤 `navigate("export")`, 실패면 머묾

테스트: `npm test -- features/editor` (Vitest, ipc 모의, 고정값 `ipc/overview.testkit`) — editor·state·props(T21.2 패널 머리·묶음·`편집` 이름, 복사 중 잠금)·stage(T8.x)·toolbar(T21.12·T21.13·잠금 공유·400 없는 패밀리·크기 오류)·panel(T21.7·T21.8)·chat·chip(T22.1·T22.3·T22.4)·editJob·undo·autosave(T10.2)·템플릿 language(T14.10)·skills(T15.7·T15.8)·T20.3(PC 폰트 복사 뒤 다시 읽기)
