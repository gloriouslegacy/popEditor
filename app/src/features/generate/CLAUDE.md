# app/src/features/generate — 시안 생성 화면 (F4·F5·F6·F19)
역할: 왼쪽 AI 패널(대화 줄·입력 카드·스킬 칩·첨부 `+`·AI 고르기·프리셋·시안 수)·오른쪽 진행·실패·시안 비교 목록·템플릿. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5(113줄 자동 전환 없음)·F6·F12·F13(성공 뒤 사용량 1회)·F14·F15 · docs/spec/v020.md F19(시안 목록 수명·고르기만·`이 시안으로 편집`)·F21(T21.2·T21.7·T21.8·T21.11)·F22 · docs/nav-drafts/s4-structure.md · s56-structure.md §4·§5 · s8-structure.md §3·§11(VG0~VG5) · docs/design/ui.md `v0.2.0 화면 배치` 시안 생성 · 모양 참고 prototype/v2-generate.html(손으로 다시 씀, import·복사 금지)
공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀) · `FailPanel`(`title`·`hint`·`inline`(바깥 여백 없음, editor AI 패널), editor 가 씀)
의존
- 나가는 것: ipc(jobs·assets(import·paste·retainTmp)·templates·presets·projects·fonts.list·fonts.layout·assetUrl·asAppError)·settings(index: useAiOverview·AiPick·ConnValue·requestChoice·providerError·refreshUsageOf · 스킬 `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`)·canvas(DesignView·useLayouts·useFontDeps)·ui(AiPanel·PromptCard·Icon·useMenuButton·format·getLanguage·nav `ScreenProps.openSettings`)·domain
- 들어오는 것: shell·editor(FailPanel)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일·내부 DOM 에 닿는 CSS 선택자, prototype
| 파일 | 역할 |
|---|---|
| GenerateScreen.tsx · Generate.module.css | 왼쪽 AI 패널 열 + 오른쪽 JobArea·템플릿 조립. 폼에 `busy`·`onStop`(= `run.stop`)·`done`·`job`(작업 상태)·`onOpenSkills` 전달. 생성 중 잠금은 프리셋·시안 수 `fieldset` + 칩·`+`·입력칸 따로(카드 단추는 잠그지 않음 — 취소) |
| JobArea.tsx | `useGenerateRun`(작업·마지막 보낸 요청·제출·`stop`(생성 중·이미 보낸 취소 아닐 때만 cancel 1회)·포커스: 시작 → 카드 단추, 끝 → 같은 단추 또는 첫 카드) + 상태 줄·진행/실패/시안 목록(`useResultList`), 목록 0 이고 생성·실패 아니면 `ResultEmpty`(상태 줄 `vh`) |
| GenerateForm.tsx · generateDraft.ts · GeneratePanel.module.css | ui `AiPanel` 안: 본문 = 보내기 전 소개·제안 3개, 보낸 뒤 `GenerateTalk` / 맨 아래 `PromptCard`(보내기 `시안 만들기` ↔ 생성 중 같은 단추 `취소`, T21.11; `+` 첨부 메뉴; Enter 보냄) + 카드 아래 `AiPick`(생성 = 기본 AI, 없으면 안내 + 설정 열기) + 프리셋·시안 수. `connRequest` = `requestChoice` + 이번 모델·강도(설정 저장 없음). `providerError` 면 만들기 막음. 프롬프트 trim 후 1~2000, 시안 수 1~4(기본 3). 스킬: `useSkillField("generate", …)` 팝업(`up`)·칩, `useChips(done)` 칩 수명, `skill.error` 면 막고 `SkillOverAlert`. 323줄 — 더하기 전에 나눔 |
| GenerateTalk.tsx(+talk.test) | 대화 줄(T21.2): 마지막 보낸 프롬프트 말풍선 + AI 답 한 줄을 작업 상태에서 계산(진행 `I_GEN_RUNNING`·성공 `I_GEN_TALK_DONE{n}`·실패·0안 `I_GEN_TALK_FAIL`·취소 `E_CANCELLED`, 연결 이름 머리). 저장 없음, 화면을 떠나면 비움(시안 목록과 달리, 메인 수용 2026-12-17). live 영역 아님(오른쪽 status 줄이 읽음) |
| Attachments.tsx · useAttachments.ts · AttachList.tsx · Attachments.module.css | 첨부 `+` 메뉴(`사진 첨부`·`파일에서 추가…`, 늘 위로)·끌어 놓기·형식·개수 즉시 거부(크기는 ipc)·하나씩 가져오기·참고만 PDF 안내·클립보드(T5.14: 글자형 입력칸 포커스 + 글자면 기본 붙여넣기, 그 밖은 `assets.paste(remaining, nextIndex, getLanguage())`) / 목록·빼기. tmp 정리는 resultStore 의 retainTmp 만(F19) |
| resultStore.ts(+test) | 시안 비교 목록(F19), 앱 전체 하나·세션 메모리만: `getResultList`·`useResultList`·`replace(ev, attachments, inputKeys)` — 1안 이상 든 done 일 때만 교체(실패·취소·0안이면 앞 목록·tmp 그대로), 교체 때 `assets.retainTmp(목록 키 ∪ 입력칸 키)` 한 번. `opened[i]` = 열었던 프로젝트 id(다시 열면 그 프로젝트) |
| TemplateGallery.tsx(+module.css) | 기본/내 템플릿 방향별 묶음·자동 선택. 기본 템플릿 이름은 키(`L_TPL_BUILTIN_*`)라 `format`, 내 템플릿은 글 그대로 |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | 대기→진행→결과/실패/대기(취소). `done` 이면 그 연결 `refreshUsageOf`. 진행 중 떠나면 jobs.cancel. 진행 상자에 취소 단추 없음(입력 카드 단추 하나, 취소 실패 원인은 진행 상자에). 실패 단추: 다시 시도·`L_GEN_RETRY_OTHER`(`retryOther`, null 이면 숨김)·설정 열기 |
| ResultGallery.tsx · VariantCard.tsx · ResultGallery.module.css | 머리(`n개 중 m개`) + 주 버튼 `이 시안으로 편집`(고른 카드가 있을 때만) · 카드 누르면 고르기만(F19) · 경고 배지 3종 · `ResultEmpty` · 편집 = projects.create(그 시점 언어, 열었던 id 가 있으면 재사용) → navigate("editor", id). `.inline` 은 FailPanel 용 |
규칙
- 수치 한계는 domain `limits` 만. 문구는 카탈로그, 오류는 `formatError`. 저장 기본 글을 만드는 ipc(paste·projects.create)는 그 시점 `getLanguage()`
- 연결 판정은 settings 의 connChoice·providerError 만, 스킬은 `useSkillField` 만. 고른 연결이 못 쓰게 돼도 다른 연결로 바꾸지 않는다(F22 자동 없음)
- 시험은 늘 있는 live 영역 때문에 전역 `getByRole("alert")` 대신 내용·범위로. live 줄은 비어도 `display:none` 금지(`vh`). 문구는 `format(키)` 로 찾음(글자 직접 비교 금지)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(2026-12-17 사용자 확정). 실제 웹뷰에서 입력칸 밖 Ctrl+V 가 paste 이벤트로 오는지는 [모름]
테스트: `npm test -- features/generate` (Vitest, ipc 모의, 고정값 `ipc/overview.testkit`) — T5.1~T5.7·T5.11·T5.12(model.test)·T5.14(Attachments)·T4.1·T4.4·T6.1·T6.5·T6.7·T12.21·T13·T14.10·T19.x(resultStore·result.test)·T21.2(talk.test·screen.test)·T21.7(screen)·T21.11(job.test)·T22.x(provider.test)·skills.test(T15.7·T15.8)
