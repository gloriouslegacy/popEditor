# app/src/features/generate — 시안 생성 화면 (F4·F5·F6)
역할: 요청 입력(프롬프트·프리셋·시안 수·제공자·모델·강도·첨부·템플릿)·진행·실패·결과 비교 화면. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F6·F12·F13(성공 뒤 사용량 1회) · docs/nav-drafts/s4-structure.md 74행·H26~H29·§6 · docs/design/ui.md · 모양 참고 prototype/generate.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀) · `FailPanel`(`title`·`hint`, editor 가 씀)

의존
- 나가는 것: ipc(jobs·assets(import·paste·clearTmp)·templates·presets·projects·fonts.list·fonts.layout·assetUrl·asAppError)·settings(index: useAiOverview·ProviderField·ModelEffortField·providerError·refreshUsageOf)·canvas(DesignView·useLayouts·useFontDeps)·ui·domain
- 들어오는 것: shell·editor(FailPanel)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| GenerateScreen.tsx | 왼쪽 폼(352px, 진행 중 `fieldset disabled`) + 오른쪽 JobArea·템플릿 갤러리 조립 |
| JobArea.tsx | `useGenerateRun`(작업·마지막 보낸 요청·제출·포커스 복귀) + 상태 줄·진행/실패/결과 묶음 |
| GenerateForm.tsx · generateDraft.ts | 프롬프트·시안 수·제공자·모델·강도·첨부 조립, 이번 요청 `choice`(제공자 바뀜·자동 대상 바뀜이면 null). 프롬프트 trim 후 1~2000, 시안 수 1~4(기본 3). `providerError` 는 settings 것을 auto 로 |
| Attachments.tsx | 파일 추가·끌어 놓기, 형식·개수 즉시 거부(크기는 ipc), 하나씩 가져오기, 참고만 PDF 안내, 언마운트·도중 떠남 → clearTmp. 클립보드(F5 T5.14): 버튼 + window paste(이 컴포넌트가 떠 있을 때만) — 글자형 입력칸 포커스 + 글자면 기본 붙여넣기, 그 밖은 `assets.paste(remaining, nextIndex)` 한 경로, 안내(I_CLIPBOARD_EMPTY)는 첨부 오류 자리, 번호는 화면을 떠나면 1, 크기 표시 없음 |
| TemplateGallery.tsx | 기본/내 템플릿 방향별 묶음, 자동 선택, 썸네일 placeholders |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | 대기→진행→결과/실패/대기(취소). `done` 을 받으면 그 연결 `refreshUsageOf`(기다리지 않음). 진행 중 떠나면 jobs.cancel. 실패 버튼: 다시 시도·다른 제공자로(`retryOther`, null 이면 숨김)·설정 열기. 포커스: 진행 → 취소, 실패 → 첫 버튼, 결과 → 첫 카드 |
| ResultGallery.tsx · VariantCard.tsx · ResultGallery.module.css | 성공 카드 N장·"N개 중 M개", 경고 배지 3종. 선택 → projects.create → navigate("editor", id) |
| Generate.module.css | 화면 스타일(칸 CSS 는 settings/Fields.module.css 와 같은 값 두 벌 — 바꿀 때 함께) |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`
- 테스트는 늘 있는 live 영역 때문에 전역 `getByRole("alert")` 대신 내용·범위로 찾는다. live 줄은 비어도 `display:none` 금지(ui/global.css `vh`)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다
- 실제 웹뷰(WebView2·WebKitGTK)에서 입력칸 밖 포커스의 Ctrl+V 가 paste 이벤트로 오는지는 [모름] — 안 오면 keydown 보조 경로
테스트: `npm test -- features/generate` (Vitest, ipc 모의) — T5.1~T5.7·T5.11·T5.12(model.test)·T5.14(Attachments 클립보드)·T4.1·T4.4·T6.1·T6.5·T6.7(화면)·T13(job.test 성공 뒤 사용량 1회)·provider.test(ProviderField·providerError)
