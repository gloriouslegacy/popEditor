# app/src/features/editor — 편집 화면 (F7 AI 대화 수정 · F8 직접 편집)
역할: 열린 프로젝트 시안의 직접 편집·AI 대화 수정·되돌리기·최신 프리셋 재적용·내 템플릿 저장·자동 저장. 편집 흐름·저장 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F7·F8·F10·F13(수정 성공 뒤 사용량 1회) · docs/nav-drafts/s5-structure.md · docs/design/design-format.md F7 · docs/design/ui.md(편집 화면 배치 2026-12-10) · 모양 참고 prototype/editor.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `EditorScreen`(shell screens 가 씀, needsProject), `SaveStatus`(shell 상태줄 왼쪽)

의존
- 나가는 것: ipc(projects·jobs·templates·presets·fonts·assetUrl)·canvas(DesignView·useLayouts·useFontDeps)·settings(index: useAiOverview·ProviderField·ModelEffortField·providerError·refreshUsageOf)·generate(index: FailPanel)·ui(Modal·messages)·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| EditorScreen.tsx · useEditorDialogs.ts · Editor.module.css | 3단 배치(왼쪽 전체 AI 대화 · 가운데 캔버스 · 오른쪽 요소 목록 위·속성 아래)·상단 막대(되돌리기·재적용·템플릿 저장)·확인창 상태·알림 줄 |
| useProject.ts | projects.open·history 불러오기(늦은 응답 버림, id 바뀌면 초기화)·canUndo·autosave 반환 |
| useEditor.ts · editorState.ts · fieldRules.ts · fitHeight.ts · geometry.ts | 시안 상태 reducer(rev·reset·선택)·칸 범위 규칙(E_RANGE·E_FORMAT)·넘치는 글자 높이 자동 확장·좌표 변환 |
| Stage.tsx · useStagePointer.ts · Stage.module.css | 캔버스·선택 테두리·끌기(배율로 나눠 정수, 범위 끝 붙임)·안전 여백 표시 |
| PropsPanel.tsx · LayersList.tsx · Panels.module.css | 속성 8종·이미지 설명 / 요소 목록 |
| ChatColumn.tsx · ChatPane.tsx · EditProgress.tsx · ModelChip.tsx · Chat.module.css | AI 수정 연결(`useAiEdit`)·대화 기록·빈 대화 예시 요청·입력칸 안 모델 칩 팝업(이번 요청만 choice)·경과 초·취소·덮어쓰기 확인 |
| useEditJob.ts · summary.ts | AI 수정 한 번: 보냄 → edited(그 연결 `refreshUsageOf`, 화면을 떠난 뒤 온 결과는 조회 안 함 · rev 같으면 onApply, 다르면 확인) / 실패·취소·이탈·적용 안 함 기록 / 변경 요약 5개+`외 n건`·`변경 없음` |
| EditConfirm.tsx · ReapplyDialog.tsx · SaveTemplateDialog.tsx | 덮어쓰기·되돌리기 확인 / 재적용 확인 / 내 템플릿 저장 |
| useAutosave.ts · SaveStatus.tsx | 300ms 디바운스·maxWait 1초·세대 번호·30초 재시도·`run(action)` 직렬화(성공하면 action 중 변경 버리고 저장됨) / 저장 상태 글자 |

규칙
- 결과 적용·되돌리기·재적용은 `autosave.run` 안에서(대기 저장이 결과를 덮지 않게). AI 작업 중 되돌리기·재적용·보내기 끔, 편집기를 떠나면 작업 취소
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. design 참조 고정
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(확대·축소 없음, 주 버튼 "출력"은 F9)

테스트: `npm test -- features/editor` (Vitest, ipc 모의) — editor·state·props·stage(T8.x)·chat·chip·editJob(T13 성공 뒤 사용량 1회 포함)·undo(T7.x)·autosave(T10.2)
