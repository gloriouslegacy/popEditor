# app/src/features/generate — 시안 생성 화면 (F4·F5·F6)
역할: 요청 입력(프롬프트·프리셋·시안 수·첨부·템플릿)·진행·실패·결과 비교 화면. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F6 · docs/nav-drafts/s4-structure.md 74행·H26~H29 · docs/design/ui.md · 모양 참고 prototype/generate.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(jobs·assets·templates·presets·projects·fonts.layout·settings)·canvas(DesignView·useLayouts)·ui·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할(계획 — 발주마다 채움) |
|---|---|
| GenerateScreen.tsx | 왼쪽 요청 폼 + 오른쪽 상태(빈·진행·실패·결과)·템플릿 갤러리 배치 |
| GenerateForm.tsx · generateDraft.ts | 입력 상태와 즉시 검증(프롬프트 1~2000자, 시안 수 1~4 — limits), 버튼 활성 규칙 |
| TemplateGallery.tsx | 기본/내 템플릿 묶음, 프리셋과 방향 다름 표시, 썸네일은 canvas DesignView |
| Attachments.tsx | 첨부 형식·크기·개수 즉시 거부(H27) |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | 작업 상태 기계·진행·8원인 실패(H28) |
| ResultGallery.tsx · VariantCard.tsx | 시안 N 카드·선택 → projects.create → editor(H29) |

규칙
- 수치 한계는 domain `limits` 만(promptMaxChars·designsMin/Max·attachmentsMax). 문구는 `ui/messages`(카탈로그), 오류는 `formatError`
- 화면 떠날 때 `assets.clearTmp()`(tmp 첨부 비우기). 생성 작업 구독은 언마운트 때 해제
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(필요하면 메인에게 보고)

테스트: `npm test -- features/generate` (Vitest, ipc 모의)
