# app/src/features/editor — 편집 화면 (F7 AI 대화 수정 · F8 직접 편집)
역할: 열린 프로젝트 시안의 직접 편집·AI 대화 수정(스킬 칩 포함)·되돌리기·최신 프리셋 재적용·내 템플릿 저장·자동 저장·출력 화면으로 이동. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5(113줄 자동 전환 없음)·F7·F8·F9(출력 버튼)·F10·F12(234줄 AI 창 글자 크기·맞춤법, 235줄 칩)·F13(수정 성공 뒤 사용량 1회)·F14·F15(스킬 칩) · docs/design/connect.md V-10 · docs/nav-drafts/s5-structure.md · docs/nav-drafts/s56-structure.md §4·§5(F8) · docs/nav-drafts/s6-structure.md §4-2(출력 버튼) · docs/design/design-format.md F7 · docs/design/ui.md(편집 화면 배치 2026-12-10) · 모양 참고 prototype/editor.html·skill-pick.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject), `SaveStatus`(shell 상태줄 왼쪽)

의존
- 나가는 것: ipc(projects·jobs·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·settings(index: useAiOverview·useGeneral·ConnChip·ConnValue·autoTarget·requestChoice·providerError·refreshUsageOf · 스킬 `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`)·generate(index: FailPanel)·ui(Modal·messages·format·nav `ScreenProps.openSettings`)·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx · useEditorDialogs.ts · Editor.module.css | 3단 배치(왼쪽 전체 AI 대화 · 가운데 캔버스 · 오른쪽 요소 목록 위·속성 아래)·상단 막대(되돌리기·재적용·템플릿 저장·끝에 주 버튼 `출력`)·확인창 상태·알림 줄. 대화 칸에 `openSettings?.("skills")` 를 넘김 |
| useProject.ts | projects.open·history 불러오기(늦은 응답 버림, id 바뀌면 초기화)·canUndo·autosave 반환. `run`·`saveNow` 는 한 줄로 세워 겹치지 않음 |
| useEditor.ts · editorState.ts · fieldRules.ts · fitHeight.ts · geometry.ts | 시안 상태 reducer(rev·reset·선택)·칸 범위 규칙(E_RANGE·E_FORMAT)·넘치는 글자 높이 자동 확장·좌표 변환 |
| Stage.tsx · useStagePointer.ts · Stage.module.css | 캔버스·선택 테두리·끌기(배율로 나눠 정수, 범위 끝 붙임)·안전 여백 표시 |
| PropsPanel.tsx · LayersList.tsx · Panels.module.css | 속성 8종·이미지 설명 / 요소 목록 |
| ChatColumn.tsx · ChatPane.tsx · EditProgress.tsx · Chat.module.css | AI 수정 연결(`useAiEdit`)·대화 기록·빈 대화 예시 요청·입력칸 안 `ConnChip`(처음 null → 마지막 사용 연결 → 자동, 작업 중 끔, `popoverFill` 로 팝업이 대화 칸 폭)·`connRequest`(자동이면 autoTarget id·choice 없음 — jobs_edit 는 auto 를 받지 않음, 연결이면 requestChoice + 이번 모델·강도)·providerError 면 보내기 막고 `role="alert"` 줄(E_NO_PROVIDER 는 칩이 보여 생략)+설정 열기·입력칸 `spellCheck`=일반 항목·기록·입력 글자 `var(--chat-font)`·경과 초·취소·덮어쓰기 확인. 스킬(칩 props 필수): `useSkillField("edit", …)` 로 팝업(`up` — 입력칸 위)·칩 줄(입력칸 위)·콤보박스 속성, 안내 줄 `aria-describedby`, `skill.error` 면 보내기 막고 `SkillOverAlert`(글 아래 설정 열기 — 생성과 같은 모양, 스킬 절) |
| useEditJob.ts · summary.ts | AI 수정 한 번: 보냄(칩 있을 때만 `skills`) → edited(그 연결 `refreshUsageOf`, 화면을 떠난 뒤 온 결과는 조회 안 함 · rev 같으면 onApply, 다르면 확인) / 실패·취소·이탈·적용 안 함 기록 / 변경 요약 5개+`외 n건`·`변경 없음`(숫자는 `formatCount`). 문장·칩은 적용 성공 때만 `clearInput`(실패·취소·확인 "아니오"·적용 실패면 남김), 재시도는 마지막 보낸 칩. 본체 55줄 — 고칠 때 `applyEdited` 로 뗌 |
| EditConfirm.tsx · ReapplyDialog.tsx · SaveTemplateDialog.tsx | 덮어쓰기·되돌리기 확인 / 재적용 확인 / 내 템플릿 저장(`templates.save` 에 그 시점 `getLanguage()` — 자리표시 글 언어, F14 #25) |
| useAutosave.ts · SaveStatus.tsx | 300ms 디바운스·maxWait 1초·세대 번호·30초 재시도·`run(action)` 직렬화(성공하면 action 중 변경 버리고 저장됨)·`saveNow()`(대기분·실패분을 지금 저장하고 이어지는 저장까지 기다림, 대기분 없으면 저장 없이 끝, 실패면 그 오류로 거부 — 재시도는 평소대로)·저장 시각은 `Date` 로 두고 / 저장 상태 글자가 그릴 때 `formatTime`(#22) |

규칙
- 결과 적용·되돌리기·재적용은 `autosave.run` 안에서(대기 저장이 결과를 덮지 않게). AI 작업 중 되돌리기·재적용·보내기·칩·출력 끔, 편집기를 떠나면 작업 취소. 입력칸·스킬 칩은 작업 중에도 고칠 수 있고 결과 적용 때 그때의 문장·칩을 지움(받아들임)
- 연결 판정은 settings 의 connChoice·providerError, 스킬 배선·판정은 settings 의 `useSkillField` 만. 직접 고른 연결이 못 쓰게 돼도 자동으로 바꾸지 않는다. 마지막 사용 연결은 성공 때만 백엔드가 갱신
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. design 참조 고정
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(확대·축소 없음). `출력` = `saveNow` 가 끝난 뒤 `navigate("export")`, 실패면 머물고 버튼만 다시 켬(상태줄이 오류), 그사이 편집기를 떠났으면 이동 안 함, 이동 중 끔(F9)

테스트: `npm test -- features/editor` (Vitest, ipc 모의, 고정값 `ipc/overview.testkit` makeOverview·subConn·subConns — 새 칸만) — editor·state·props·stage(T8.x)·chat(맞춤법·연결)·chip(T7.9·T12.20·T7.12·T5.11 상당)·editJob(T13 성공 뒤 사용량 1회 포함)·undo(T7.x·출력 버튼 saveNow·실패 머묾·떠나면 이동 안 함)·autosave(T10.2)·템플릿 저장 language(T14.10)·skills(T15.7·T15.8 팝업·칩·초과·칩 수명)
