# app/src/features/generate — 시안 생성 화면 (F4·F5·F6)
역할: 요청 입력(프롬프트·프리셋·시안 수·제공자·모델·강도·첨부·템플릿)·진행·실패·결과 비교 화면. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5·F6 · docs/nav-drafts/s4-structure.md 74행·H26~H29·§6 · docs/design/ui.md · 모양 참고 prototype/generate.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(jobs·assets·templates·presets·projects·fonts.list·fonts.layout·assetUrl·asAppError)·settings(index: useAiOverview·statusKey)·canvas(DesignView·useLayouts)·ui·domain
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| GenerateScreen.tsx | 왼쪽 폼(352px, 진행 중 `fieldset disabled`) + 오른쪽 JobArea·템플릿 갤러리 조립 |
| JobArea.tsx | `useGenerateRun`(작업·마지막 보낸 요청·제출·포커스 복귀) + 상태 줄·진행/실패/결과 묶음. 요청 = 폼 값(`...input`) + templateId + provider(자동이면 "auto") |
| GenerateForm.tsx · generateDraft.ts | PromptField·CountField·ProviderField·ModelEffortField·Attachments 조립, 이번 요청 `choice` state(제공자 칸 바뀜·자동 대상 바뀜이면 렌더 중 null). `onSubmit(input, attached)` — input `{presetId, prompt, count, attachments, provider(null=자동), choice?}`. 프롬프트 trim 후 코드포인트 1~2000, 시안 수 1~4(기본 3) |
| ProviderField.tsx | 자동(기본 제공자 이름)·제공자 목록, 사용 불가는 "이름 (상태)" 비활성. 확인 끝난 뒤 E_NO_PROVIDER·E_PROVIDER_UNUSABLE 칸 오류 + 설정 열기, 만들기 막음 |
| ModelEffortField.tsx | 표시 제공자(직접 고른 것, 자동이면 기본 제공자) 설정값 표시·바꾸면 `{provider, model, effort}`, 안 바꾸면 choice 없음. 첫 확인 전 둘 다 끔("확인 중"), efforts 비면 강도 끔("지원 안 함"). 설정 저장 안 함. 라벨은 settings 의 `L_AI_*` 키 재사용 |
| Attachments.tsx | 파일 추가·끌어 놓기, 형식·개수 즉시 거부(크기는 ipc), 하나씩 가져오기, E_FILE_BROKEN 빼고 진행/취소, 참고만 PDF 안내, live 영역 상시, 언마운트·도중 떠남 → clearTmp |
| TemplateGallery.tsx | 기본/내 템플릿 방향별 묶음, 프리셋과 방향 다름, 자동 선택(끄면 프리셋 방향 첫 템플릿), 썸네일 placeholders(사진·로고 자리 같은 회색) |
| useLayoutDeps.ts | 썸네일·결과 카드 공용 `{fetch, fontUrlOf, fontVersion}`, 목록 전엔 null(editor 에 복사본 — 공용화는 단계 6) |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | 대기→진행→결과/실패/대기(취소). 종단 이벤트·언마운트 때 구독 해제, 진행 중 떠나면 jobs.cancel. 실패 버튼: 다시 시도(authOverride 뺌, choice 유지)·다른 제공자로(retryOther, choice 없음)·API 키로(choice 유지)·설정 열기(E_CLI_MISSING·E_KEY·E_KEY_READ·E_NO_PROVIDER·E_PROVIDER_UNUSABLE). 오류는 `asAppError(e, cmd, "generate")`. 포커스: 진행 → 취소, 실패 → 첫 버튼, 결과 → 첫 카드, 취소 → 시안 만들기 |
| ResultGallery.tsx · VariantCard.tsx · ResultGallery.module.css | 성공 카드 N장·"N개 중 M개", 카드: 미리보기·이름·템플릿·제공자·경고 배지 3종·이미지 설명. 선택 → projects.create(잠금 한 번) → navigate("editor", id), 실패는 오류·재선택 |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그(임시 상수 금지), 오류는 `formatError`
- 테스트는 늘 있는 live 영역 때문에 전역 `getByRole("alert")` 대신 내용·범위로 찾는다. live 줄은 비어도 `display:none` 금지(ui/global.css 전역 `vh` 클래스)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(목업의 프리셋 관리·AI 설정 링크 안 만듦)
테스트: `npm test -- features/generate` (Vitest, ipc 모의) — T5.1~T5.7·T5.11·T5.12(model.test)·T4.1·T4.4·T6.1·T6.5~T6.7(화면)
