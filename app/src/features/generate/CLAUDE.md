# app/src/features/generate — 시안 생성 화면 (F4·F5·F6)
역할: 요청 입력(프롬프트·스킬 칩·프리셋·시안 수·연결 칩·첨부·템플릿)·진행·실패·결과 비교 화면. 생성 흐름이나 화면 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md F4·F5(113줄 예외: 직접 고른 연결 사용 불가 → 자동 전환 없음, 2026-12-09 사용자 확정)·F6·F12·F13(성공 뒤 사용량 1회)·F14·F15(스킬 칩) · docs/spec/v020.md F19(시안 목록 수명)·F21(배치)·F22 · docs/design/connect.md V-10 · docs/nav-drafts/s4-structure.md 74행·H26~H29·§6 · docs/nav-drafts/s55b-structure.md(Q5) · docs/nav-drafts/s56-structure.md §4·§5(F7) · docs/nav-drafts/s8-structure.md §3·§11 · docs/design/ui.md · 모양 참고 prototype/v2-generate.html·skill-pick.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `GenerateScreen`(shell screens 가 씀) · `FailPanel`(`title`·`hint`, editor 가 씀)

의존
- 나가는 것: ipc(jobs·assets(import·paste·clearTmp·retainTmp)·templates·presets·projects·fonts.list·fonts.layout·assetUrl·asAppError)·settings(index: useAiOverview·ConnChip·ConnValue·requestChoice·providerError·refreshUsageOf · 스킬 `useSkillField`·`SkillOverAlert`·`SkillPopup`·`SkillChips`)·canvas(DesignView·useLayouts·useFontDeps)·ui(format·getLanguage·nav `ScreenProps.openSettings` 등)·domain
- 들어오는 것: shell·editor(FailPanel)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, prototype

| 파일 | 역할 |
|---|---|
| GenerateScreen.tsx | 왼쪽 폼(352px, 진행 중 `fieldset disabled`, 칩에 `busy`) + 오른쪽 JobArea·템플릿 갤러리 조립, 폼에 `onOpenSkills`(= `openSettings("skills")`)·`done` 전달 |
| JobArea.tsx | `useGenerateRun`(작업·마지막 보낸 요청·제출·포커스 복귀) + 상태 줄·진행/실패/결과 묶음 |
| GenerateForm.tsx · generateDraft.ts | 프롬프트·시안 수·첨부 + 아래 막대 `ConnChip`(처음 자동, lastProvider null, `모델 관리…` = onOpenSettings). `connRequest`: 자동이면 provider null·choice 없음, 연결이면 `requestChoice` + 이번에 고른 모델·강도(설정 저장 없음). `providerError` 가 있으면 만들기 막고 `설정 열기` + 다음 줄 `role="alert"` 문구(E_NO_PROVIDER 는 칩이 이미 보여 생략). 프롬프트 trim 후 1~2000, 시안 수 1~4(기본 3). 스킬(F15): `useSkillField("generate", …)` 로 팝업(입력칸 아래)·칩·콤보박스 속성, 프롬프트 blur 는 touched 뒤 `comboProps.onBlur`. `useChips(done)` — 칩 상태·수명(결과면 비움·실패/취소면 남김, 재시도는 마지막 요청 그대로라 같은 칩). `skill.error` 면 만들기 막고 `SkillOverAlert`(설정 열기 = 스킬 절). 칩이 있을 때만 요청에 `skills` |
| Attachments.tsx | 파일 추가·끌어 놓기, 형식·개수 즉시 거부(크기는 ipc), 하나씩 가져오기, 참고만 PDF 안내, 언마운트·도중 떠남 → clearTmp(F19 에서 resultStore 의 retainTmp 로 바뀜). 클립보드(F5 T5.14): 버튼 + window paste(이 컴포넌트가 떠 있을 때만) — 글자형 입력칸 포커스 + 글자면 기본 붙여넣기, 그 밖은 `assets.paste(remaining, nextIndex, getLanguage())` 한 경로(이름 언어는 붙여넣는 시점), 안내(I_CLIPBOARD_EMPTY)는 첨부 오류 자리, 번호는 화면을 떠나면 1, 크기 표시(formatCount KB). 306줄 — F21 에서 `useAttachments`·`AttachList` 로 나눔(s8 §11-1) |
| resultStore.ts(+test) | 시안 비교 목록(F19), 앱 전체 하나·세션 메모리만(새로 켜면 빔): `getResultList`·`useResultList`·`replace(ev, attachments, inputKeys)` — 1안 이상 든 done 일 때만 교체(실패·취소·0안이면 앞 목록·tmp 그대로, false), 교체 때 `assets.retainTmp(목록 키 ∪ 입력칸 키)` 한 번(실패해도 목록은 바뀜, `asAppError` 만). `opened[i]` 는 열었던 프로젝트 id 칸(R6 이 채움). 아직 화면 연결 전(R3~R8) |
| TemplateGallery.tsx | 기본/내 템플릿 방향별 묶음, 자동 선택, 썸네일 placeholders. 기본 템플릿(`builtin`)의 이름은 키(`L_TPL_BUILTIN_*`)라 `format(name)` 으로, 내 템플릿 이름은 사용자 글 그대로 |
| useGenerateJob.ts · ProgressPanel.tsx · FailPanel.tsx | 대기→진행→결과/실패/대기(취소). `done` 을 받으면 그 연결 `refreshUsageOf`(기다리지 않음). 진행 중 떠나면 jobs.cancel. 실패 버튼: 다시 시도·`다른 제공자로 재시도 (<짧은 이름>)`(`retryOther`, null 이면 숨김)·설정 열기(E_LOGIN 포함). 포커스: 진행 → 취소, 실패 → 첫 버튼, 결과 → 첫 카드 |
| ResultGallery.tsx · VariantCard.tsx · ResultGallery.module.css | 성공 카드 N장·"N개 중 M개", 경고 배지 3종. 카드의 템플릿 이름은 `templateId` 가 `builtin-` 로 시작하면 키로 보고 `format`. 선택 → projects.create(그 시점 언어) → navigate("editor", id) |
| Generate.module.css | 화면 스타일(goBar 는 줄바꿈 — 칩·만들기 오른쪽, 안내·오류 줄은 한 줄 전체, 프롬프트 칸 `min-height: min-content`). 스킬 초과 안내 모양은 skillPick `Pick.module.css`. 270줄 — F21 배치에서 나눔(s8 §11-3) |

규칙
- 수치 한계는 domain `limits` 만. 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. 저장 기본 글을 만드는 ipc(paste·projects.create)는 그 시점 `getLanguage()` 를 넘김
- 연결 판정은 settings 의 connChoice·providerError 만, 스킬 배선·판정은 settings 의 `useSkillField` 만(화면 새 판정 금지). 직접 고른 연결이 못 쓰게 돼도 자동으로 바꾸지 않는다
- 테스트는 늘 있는 live 영역 때문에 전역 `getByRole("alert")` 대신 내용·범위로 찾는다. live 줄은 비어도 `display:none` 금지(ui/global.css `vh`). 프롬프트는 `getByLabelText`(role 은 combobox)
- 명세 F 에 없는 컨트롤은 목업에 있어도 만들지 않는다(v0.2.0 목업만의 새 동작은 F21 에서 제외 — 2026-12-17 사용자 확정)
- 실제 웹뷰(WebView2·WebKitGTK)에서 입력칸 밖 포커스의 Ctrl+V 가 paste 이벤트로 오는지는 [모름] — 안 오면 keydown 보조 경로
테스트: `npm test -- features/generate` (Vitest, ipc 모의, 고정값 `ipc/overview.testkit` makeOverview·subConn·subConns) — T5.1~T5.7·T5.11·T5.12(model.test 칩)·T5.14(Attachments 클립보드)·T4.1·T4.4·T6.1·T6.5·T6.7(화면)·T12.21·T13(job.test 성공 뒤 사용량 1회)·T14.10(paste·create language, gallery 기본 이름 ko·en)·T19.4(resultStore.test 교체 규칙)·provider.test(칩 기본·providerError)·skills.test(T15.7·T15.8 팝업·칩·초과·칩 수명)
