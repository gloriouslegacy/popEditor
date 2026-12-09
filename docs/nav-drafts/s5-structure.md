# 단계 5 (F8 → F7, + F10 썸네일) — 구조안·발주 분할표 (초안, architect 2026-12-09)

> 갱신 2026-12-09(2차): §7 질문 1~5 사용자 답·M1~M6 채택 + spec F7·F8 2차 갱신(취소·적용 안 함 기록, 재적용 때 undo 지움, path 자르지 않음, 무결성 칸, T7.8~T7.12·T8.7~T8.9) 반영. 저장 형식은 design-format.md **F7 절**(초안)이 원천 — 이 문서의 chat·undo 모양 설명은 그 절을 가리킨다. 바뀐 곳: 결정 2·3·4·5, §3, §4(P2a·P2b 신설, 발주 31건), §4-1 테스트 매핑(신설), §7, §8

> 근거: spec F7·F8·F10(F6·F9·F11 경계), design/{baseline,design-format,render,ui}.md, nav-drafts/s4-structure.md·s4-review.md §7·§13, 모듈 CLAUDE.md(editor·canvas·projects(화면)·features·src-tauri·jobs·projects·core·domain), 코드(부분 Read·grep·`wc -l`), prototype/editor.html(참고만)
> 표시: [실측] 파일·명령 근거 · [추정] · [제안] · [모름]. 경로는 `app/` 기준. 코드는 고치지 않았다.

## 0. 지금 코드에서 확인한 것
- 화면 editor: `EditorScreen.tsx` 208줄 — `useProject`(L31-55)·`Canvas`(L58-65)·`ReapplyDialog`(L70-110)·`NotOpen`(L113-131)·화면(L134-208)이 한 파일 [실측]. `useAutosave(projectId)` 는 연결만, 반환 함수를 안 쓴다(L137) [실측]. `Editor.module.css` 159 [실측]
- `useAutosave.ts`: 상태는 모듈 변수 하나(L21-27). saver 가 dispose 된 뒤 늦게 끝난 저장도 `set()` 을 부른다(L76-88) → **새 프로젝트의 표시를 이전 프로젝트 결과가 덮는다** [실측 — editor CLAUDE.md 가 적은 그 문제]. 저장 중 변경은 끝난 뒤 최신 값으로 한 번 더 보낸다(L80·L96) [실측]. AI 결과·되돌리기를 저장과 줄 세우는 수단은 없다 [실측]
- canvas: `DesignView` 는 요소마다 `<g transform>` 만 그리고 id 표식이 없다(DesignView.tsx `<g key={el.id}>`) → 클릭한 요소를 찾을 수 없다 [실측]. 레이아웃 메모 키에 x·y 가 없다 → 드래그는 레이아웃을 다시 부르지 않는다 [실측 canvas CLAUDE.md layoutMemo 행, render.md R1]
- `useLayoutDeps` 2벌(editor 51줄·generate 54줄), 차이는 주석·로그 scope 1줄 [실측 diff]. 쓰는 곳 EditorScreen·GenerateScreen·screen.test 뿐 [실측 grep]
- F10 썸네일: `ProjectCard.tsx:23-24`·`RecentProjects.tsx`(아래쪽 `styles.thumb` 빈 span) 둘 다 회색 자리 shortcut [실측]. `projects_open` 은 `open_and_repair` 를 부른다 → 썸네일 열기도 canvas≠preset 이면 design.json 을 다시 쓴다 [실측 manage.rs:51-53, store.rs:190-210]
- render: `TextLayout{lines, content_height, fallback}` 가 이미 있다(layout.rs L106-110·L179-182), TS 도 `contentHeight`·`fallback` [실측 domain/layout.ts] → **F8 높이 확장·대체 폰트 표시에 render 수정이 필요 없다**. layout.rs 343줄은 손대지 않는다
- core: `validate_design` 이 F8 범위를 이미 검사한다(테스트 `position_and_size_boundaries`·`text_size_and_length_boundaries`, 본체 L21 + `style_checks` L99) [실측]. F8 범위 키는 limits.json 에 모두 있다(elementPos·elementSize·textSize·textMaxChars) [실측]. F7 수정 문장 1000자 키는 없다 [실측]
- core 에 F7 와이어(`ops`)·`apply_ops`·`summarize_diff` 가 없다(design-format F5 는 정했지만 코드 없음) [실측 grep]. `ProjectMeta.last_provider` 는 있고 생성 때 채운다(project.rs:30-32, create.rs:62) [실측]
- `domain/safeArea.ts` 없음(domain CLAUDE.md "도입은 필요한 화면 발주 때"), 공유 fixture `shared/fixtures/safe-area/cases.json` 있음 [실측 ls]
- jobs: `lifecycle.rs` 176줄이지만 **생성 전용**이다 — `Accepted`(prompt·attachments)·`gather(&GenerateRequest)`(프리셋·템플릿까지)·`run_job(…, &GenerateRequest, …)`·`execute`→`generate` [실측 L24-160]. 작업 스레드 spawn + join 패닉 감시는 `commands.rs:60-87` 안 [실측]. 형식 오류 재요청 루프 `attempts`·`once` 는 generate 의 `Plan`·`normalize` 에 묶여 있다(generate.rs:212-277) [실측]. `ATTEMPTS`=2 는 F7 "형식 오류 2회 → E_BAD_RESPONSE" 와 같은 값 [실측 L230]
- jobs 줄 수: commands.rs 181 · generate.rs 318 · prompt.rs 256 · events.rs 118 · mod.rs 99 · generate_tests.rs 500(더하지 않음) · commands_tests.rs 385 [실측 wc]
- projects 줄 수: store.rs 342(**8줄 남음**) · commands.rs 195 · create.rs 155 · manage.rs 58 [실측]. `store.lock()`·`path()` 는 private [실측 L63-70]
- 오류 코드: F7·F8 이 쓰는 E_RANGE·E_FORMAT·F6 9종 모두 있다 → 새 코드 없음 [실측 messages.ko.json·jobs CLAUDE.md]. "대체 폰트" 문구 `L_WARN_FALLBACK` 있음, "일부 변경…"·"편집 중 변경…"·"AI 수정 직전…" 문구 없음 [실측 grep]
- generate 의 `FailPanel(state: FailedState)`·`ProviderField`(늘 "자동" 칸) 는 index 로 안 나간다 [실측 FailPanel.tsx:12-19, ProviderField.tsx, generate/index.ts]

## 1. 결정 항목 (권장안 · 대안 · 근거)

### 결정 1 — 선택·드래그·선택 테두리·침범 표시의 자리
- **권장: features/editor 에 둔다. canvas 는 `<g data-el={id}>` 표식 1개만 더한다** [제안]. render.md R1 "선택 테두리·핸들은 HTML 오버레이" 그대로 — editor `Stage.tsx` 가 DesignView 위에 HTML 오버레이(선택 테두리·마우스 올림 테두리·침범 표시)를 겹치고, 포인터 이벤트는 `event.target.closest('[data-el]')` 로 요소를 찾는다. 좌표 변환·회전 외접 상자·드래그 반올림·clamp 는 editor `geometry.ts`(순수). 침범 판정은 domain `isInSafeArea`(Rust 와 공유 fixture, design-format F1 이 허용한 유일한 이중 구현)
- 근거: canvas 의 수정 이유는 "그리기·캐시 규칙"(canvas CLAUDE.md L2)이다. 상호작용을 넣으면 카드·썸네일(읽기 전용 3곳)까지 편집 규칙 변경에 끌려온다. 상호작용을 쓰는 두 번째 화면이 없다(F9 미리보기도 읽기 전용) [추정]
- 대안 B: canvas 에 `EditableDesignView`(선택·드래그 포함). 얻는 것: SVG 좌표계 안에서 테두리를 그려 확대·회전 맞춤이 쉽다. 포기하는 것: canvas 가 편집 상태(선택 id·드래그 중 값)를 받게 되고, "읽기 전용 DesignView" 계약(baseline D2·canvas CLAUDE.md)을 바꾸는 경계 변경이 된다. 두 번째 사용처가 생기면 그때 옮긴다(도입 조건)

### 결정 2 — 시안 상태·되돌리기·chat.json 소유
- **권장: 편집 중 시안 = 화면 state(editor 의 reducer 하나), 저장 파일 = 백엔드 projects 가 소유(chat.json·undo.json 포함), 화면이 중개(s4 안 A 그대로 → jobs→projects 의존 없음)** [제안]
  - jobs `jobs_edit` 는 시안·프리셋·문장을 받아 **새 시안과 변경 목록만 돌려준다**(파일 안 씀)
  - 화면이 결과를 받으면(성공·실패·취소·덮어쓰기 "아니오" 모두 — 2026-12-09 사용자 확정) `projects_record_edit(id, {user, provider:{id,name}, result})` 한 번. `result` = `{ok:{before, after, summary}}` | `{failed:{code, message}}`(취소 = `E_CANCELLED`) | `"notApplied"`. 쓰기 순서·끊김 처리는 design-format F7-4(성공: undo → design → chat → project, 그 밖: chat 만, `lastProvider` 는 성공 때만)
  - 되돌리기 `projects_undo(id)` = undo.json 읽기·검증 → design.json → undo.json 지움 → 시안 반환. 재적용(F10)은 undo.json 을 지운다(F7-2)
  - 열 때 `projects_history(id) → {chat, canUndo}` 를 따로 부른다. `projects_open` 은 바꾸지 않는다(썸네일이 프로젝트마다 부르므로 chat 을 실으면 낭비) [제안]
  - 화면 쪽 줄 세우기: `useAutosave` 에 `run(action)` — 진행 중 저장이 끝나길 기다리고, 대기 중 변경은 버리고(action 의 시안이 더 새것), action 을 실행한다. record_edit·undo 가 자동 저장과 엇갈려 옛 시안이 나중에 쓰이는 일을 막는다
- **저장 형식 = design-format.md F7 절(초안 2026-12-09)**: chat.json(주고받기 1회 = 항목 1개 = 2줄, `result` ok·failed(취소 = E_CANCELLED)·notApplied, 500줄·오래된 것부터 항목째 버림), undo.json(적용 직전 시안 1개, 재시작 뒤 유지, 지우는 때 4가지), 이미지 `aiNote`(0~300자, v 안 올림), 쓰기 순서, 손상·새 형식 처리, 결정별 대안 표, 열린 질문 F7-Q1~Q4
- ~~대안 B — 되돌리기를 화면 메모리에만~~: 2026-12-09 사용자가 파일 보관을 확정 → 기각
- 대안 C — jobs_edit 이 저장까지(jobs→projects 의존): 얻는 것: 화면 왕복 1회 감소. 포기하는 것: D3 가로 의존 추가, T7.5 덮어쓰기 확인(화면이 결정) 전에 저장돼 버림 → 기각

### 결정 3 — EditorScreen 사전 분할 · useAutosave 늦은 응답
- **EditorScreen 은 지금 208줄**[실측]. F8(선택·드래그·속성·레이어)·F7(대화·되돌리기·확인창 2개)을 더하면 1파일로 600줄 이상 [추정]. 아래로 먼저 나눈다(순수 이동 발주 1건 + 기능별 새 파일). 폴더는 generate 처럼 평평하게(하위 폴더는 안내 파일이 늘어남)

| 파일 | 역할 | 수정되는 때 | 예상 줄 |
|---|---|---|---|
| EditorScreen.tsx | 화면 배치(bar·왼쪽 위 레이어/아래 대화·가운데 Stage·오른쪽 속성)·대화상자 열기 | 화면 배치 | ~180 |
| useProject.ts | 열기·원래 프리셋 존재·history 불러오기(이동 + history) | 열기 규칙 | ~80 |
| ReapplyDialog.tsx | 재적용 확인창(이동, NotOpen 함께) | 재적용 | ~80 |
| useEditor.ts | reducer + 자동 저장 + 레이아웃 + 높이 확장 + AI 적용·되돌리기(saver.run) 연결 | 편집 흐름 | ~150 |
| editorState.ts | reducer 순수(select·move·setProp·replace·undoTo, `rev` 증가) | 편집 동작 | ~120 |
| fieldRules.ts | 속성 8종 + 이미지 `aiNote`(0~300 코드 포인트, trim·비면 삭제) 입력 → 값/E_RANGE/E_FORMAT(limits, HEX) | 입력 규칙(F8 범위) | ~90 |
| fitHeight.ts | 텍스트 내용 높이 > h 면 h = ceil(contentHeight)(늘리기만, 상한 clamp) | 넘침 규칙 | ~30 |
| geometry.ts · Stage.tsx · Stage.module.css | 화면↔캔버스 좌표·회전 외접 상자·드래그 반올림 / DesignView + 오버레이·포인터·설명 있는 이미지 마우스 올림 툴팁(HTML, SVG `<title>` 아님) / 스타일 | 선택·드래그·툴팁 | ~90·~170·~90 |
| PropsPanel.tsx · LayersList.tsx · Panels.module.css | 속성 8종(폰트·굵기 = 폰트 목록)·"대체 폰트"·이미지 선택 때 `AI에 전할 설명` 칸(n/300) / 겹침 순서 표시만(위가 앞)·침범·대체 표식 | 속성 칸·레이어 표시 | ~190·~60·~150 |
| ChatPane.tsx · EditProgress.tsx · Chat.module.css | 제공자(ProviderField 자동 없음)·#imgNote(이미지 요소가 있으면 표시)·기록(성공·실패 줄)·입력 1~1000·보내기·실패(FailPanel) / 진행 중 경과 초 + 취소 버튼(generate ProgressPanel 은 단계·막대가 있어 재사용 안 함) | 대화 칸 / 진행 표시 | ~150·~50·~110 |
| useEditJob.ts · summary.ts | F7 상태 기계(idle→running→done/failed/cancelled, 요청 시 `rev`·시작 시각 기억, 취소 = `jobs.cancel`, 결과·실패 → `record_edit`) / 변경 목록 → 요약 문자열(messages) | F7 흐름 / 요약 문구 | ~150·~60 |
| EditConfirm.tsx | 덮어쓰기·되돌리기 확인창(ui/Modal) | 확인 문구 | ~60 |
| useAutosave.ts · SaveStatus.tsx · SaveTemplateDialog.tsx | 기존 + `run(action)`·늦은 응답 무시 | 저장 규칙 | ~150 |

- **useAutosave 늦은 응답(권장)**: saver 마다 세대 번호. 모듈 상태 `set()` 은 현재 saver 일 때만(이전 saver 의 늦은 성공은 무시, 늦은 실패는 지금처럼 ERROR 로그만 `unsaved=true`). 저장 중 다음 변경은 기존 규칙(끝난 뒤 최신 값 한 번) 유지. 화면 이탈은 기존 메인 결정(남은 변경을 이전 id 로 한 번, 재시도 없음) 유지 + 진행 중 AI 작업 취소 [제안]
  - 대안: 상태를 프로젝트 id 키 맵으로(`Map<id, SaveState>`, 상태줄은 현재 id 만 봄). 얻는 것: 이전 프로젝트 실패도 보존. 포기하는 것: 상태줄이 현재 id 를 알아야 해 shell→editor 계약이 바뀜 → 세대 번호가 단순

### 결정 4 — F7 백엔드(jobs)
- **권장: jobs 안 `edit.rs` 흐름(새 모듈 아님, D3 jobs 역할에 F7 이미 포함), 수명은 lifecycle 공용, 재요청 루프는 `attempts.rs` 로 꺼내 생성·수정이 같은 규칙을 쓴다** [제안]
  1. `lifecycle.rs` 일반화(순수 이동·시그니처): `Slot{id, seed, cancel}` · `providers(app) -> ProviderInputs{rows, order, auth, keys, choices}`(gather 의 제공자 부분, L62-88) · `spawn_job(app, id, channel, work)`(commands.rs:65-86 의 spawn + join 패닉 감시) · `run_job` 은 결과 이벤트를 만드는 클로저를 받는다. 생성 재료(프리셋·템플릿)는 generate 쪽 gather 에 남긴다
  2. `attempts.rs`: `attempts(plan_input, provider, name, cancel, run, notify, parse) -> Result<T, Failure>` — 한 번 실행 → 분류(once 의 오류 분기 L262-274) → parse 실패면 WARN + 취소 확인 + `retrying` → 2번째 실패 E_BAD_RESPONSE. generate 는 parse 자리에 `normalize` 를 넘긴다(동작 불변, 기존 테스트가 회귀 검사)
  3. `edit.rs`: 시안 검증(`validate_design(design, preset)` 실패 = Refused E_FORMAT) → 제공자(`select::resolve(provider, authOverride)`, **자동 없음** — 화면이 고른 id) → 모델·강도 = 그 제공자 설정값(`choices`, F7 "편집기에 바꾸는 칸 없음") → `edit_prompt::build` → `attempts`(parse = `extract_json` → `parse_ops` → `apply_ops` → `validate_design`, 실패면 형식 오류) → `Edited{provider, design, changes, skipped}`
  4. `edit_prompt.rs`: 규칙·스키마 예시(agy)·현재 시안(ID 포함 와이어 모양, **이미지는 `aiNote` 가 있으면 그 설명, 없으면 역할·크기만** — spec F7 2026-12-09 사용자 확정, 원래 파일 이름·첨부 번호도 안 넣음)·선택 요소 id 한 줄·사용자 문장·설명(JSON 문자열 안)·브랜드 킷·안전 여백. 256KiB 상한. 이미지 파일·경로·자산 키·API 키 없음, CLI 에 첨부 인자 없음(T7.7). prompt.rs(256줄)에 더하지 않는다
  5. 이벤트: `JobEvent::Edited{provider, design, changes:[DesignChange], skipped:n}` 추가(started·retrying·failed·cancelled 공용). `finished_edit` 는 failed 의 retryOther·retryKey 를 생성과 같은 규칙으로
- **요청** `jobs_edit({projectId, preset, design, message, selected?, provider, authOverride?}, onEvent) -> 작업 ID`. 경계 검사: message trim 1~`editMessageMaxChars`(1000, limits 새 키) → E_REQUIRED·E_RANGE / 요소 수 ≤ elementsMax / selected 가 시안에 없으면 **E_FORMAT**(spec F7 무결성 2026-12-09) / 제공자 사용 불가 → E_PROVIDER_UNUSABLE(F5 실행 전 판정 재사용) / authOverride "apiKey" 만 / JobStore 동시 1개(생성과 같은 자리 → 2번째 E_TOO_MANY). `projectId` 는 로그 상관용(`project=<앞 6자>`)으로만 쓴다
- **취소(T7.6)**: 기존 `jobs_cancel(작업 ID)` 그대로 — JobStore 슬롯이 생성·수정 공용이라 새 명령 없음. 1초 안 CLI 트리 종료·`cancelled` 이벤트(F6 같은 동작, 2026-12-09 사용자 확정). 화면은 캔버스 불변, 기록 `<제공자>: E_CANCELLED: 취소했습니다`·문장은 입력칸에(버튼·편집 화면 이탈 모두, spec F7 2026-12-09 사용자 확정)
- **응답 정규화**: `apply_ops` 정책 = design-format F5 표 그대로 — set 의 수치는 limits clamp, 색 오류 기본색, 텍스트 500자 자름, 모르는 props 무시(**`aiNote` 도 무시 — AI 는 설명을 못 바꿈**, F7-3), path 의 w·h set 은 d 그대로(2026-12-09 사용자 확정, design-format F6) / add 는 from_ai 의 요소 변환을 재사용(첨부·로고 번호 → 요청의 `design` 에 있는 자산 키 목록 + 프리셋 로고, 새 ID 는 시드) / 없는 id 의 set·remove 는 건너뛰고 `skipped += 1` → 화면이 `일부 변경을 적용하지 못했습니다`. ops 0개·전부 건너뜀 = 성공(변경 없음) [제안 — 메인 결정 후보 M3]
- **변경 요약**: core `summarize_diff(before, after) -> Vec<DesignChange>`(구조 값: 요소 role·id, 종류 size·color·text·font·move·resize·add·remove, from·to). 한국어 문구는 화면 `summary.ts` 가 messages 로(core 에 한국어를 두지 않음, design-format F5 "실제 적용된 차이로") [제안]
- **마지막 사용 제공자**: `project.json.lastProvider`(이미 있음) — `projects_record_edit` 가 `result:ok` 때만 갱신(변경 0개 포함). 화면 기본값 = lastProvider 가 settings 개요에서 사용 가능이면 그것, 아니면 F2 기본 제공자, 둘 다 없으면 E_NO_PROVIDER + 설정 열기 [실측 필드 · 제안 규칙]
- **형식 오류 2회 → E_BAD_RESPONSE**: `attempts` 의 ATTEMPTS=2 공용. 180초는 시도마다, 자동 전환 없음(F6 그대로)
- **테스트 파일 이름**: `jobs/edit_tests.rs`(흐름, Run 대역) · `jobs/edit_prompt_tests.rs` · 명령은 `commands_tests.rs`(385 → +100 안) · 실측 `jobs/real_cli_edit_bench.rs`(`#[ignore]`). generate_tests.rs 는 손대지 않는다(S3)
- 외부 호출 경계: 타임아웃 180초/시도, 재시도 = 형식 오류 1회만, 인증 = 설정 또는 그 요청만 API 키(F6), 취소 1초. 실패 모드 = F6 9종 + E_FORMAT(시안 검증) / 측정 = 종단 `[j=<작업>] jobs: edit provider=<id> attempt=<n> class=<코드> ms=<n> ops=<적용>/<전체> skipped=<n> project=<6자>`, 형식 오류는 `ai_wire:` 줄
- 대안 B — `edit.rs` 가 자기 재요청 루프(40줄)를 따로: 얻는 것: generate.rs 를 안 건드림(회귀 위험 0). 포기하는 것: F6 재요청 규칙(취소 확인·로그 칸·WARN/ERROR 레벨)이 두 곳에 생겨 다음 규칙 변경이 2파일이 된다. generate 테스트가 동작 불변을 잡으므로 A 가 낫다
- 대안 C — 백엔드 별도 `edit` 모듈: 기각(s4-review §4 흡수안, D3 jobs 역할)

### 결정 5 — 텍스트 넘침 높이 확장·대체 폰트·속성 범위 검증
- **높이 확장 = 화면 editor `fitHeight.ts`**(render·백엔드 무수정). 레이아웃 결과 `contentHeight` 를 이미 화면이 받는다[실측]. 규칙: 사용자 편집·AI 적용으로 **레이아웃 입력이 바뀐 요소만**, 결과가 오면 `contentHeight > h` 일 때 h = ceil(contentHeight)(elementSizeMax clamp), 줄이지 않음(design-format F2 "h = 최소 높이"). 열기만 해서는 고치지 않는다(열기마다 저장·updatedAt 이 바뀌는 것 방지) [제안]
  - 대안: 백엔드 저장 때 계산 — projects 가 fonts·render 를 알아야 함(D3 가로 의존 추가) → 기각. 출력(F9)은 h 와 무관하게 다 그리므로(render.md·design-format F2) 화면 계산으로 충분
- **대체 폰트 = 레이아웃 `fallback`**(파생값, 저장 안 함, design-format F2) — PropsPanel 의 요소 칸과 LayersList 표식. 생성 카드(VariantCard)와 같은 출처
- **속성 범위**: 화면 즉시 = `fieldRules.ts`(domain `limits` — elementPosMin/Max·elementSizeMin/Max·textSizeMin/Max·textMaxChars, 키 모두 있음[실측]) → E_RANGE 면 이전 값 복원, HEX 는 E_FORMAT. 백엔드 최종 = 기존 `validate_design`(projects_save_design 이 이미 부름 [실측 commands.rs:97-104]) — **백엔드 발주 불필요**. HEX 정규식은 presets(`presetDraft.ts:176`)와 같은 1줄 — 두 번째 쓰임이라 [제안] `ui/format.ts` 로 올리는 대신 이번엔 editor 에 복사 + shortcut 주석, 세 번째(F9)에서 ui 로
- **path 도형 W·H 비균일 변경 때 d 처리**: d 그대로, 상자만 바뀜(2026-12-09 사용자 확정, design-format F6 줄 갱신함). 화면·AI 수정 모두 w·h 만 쓰므로 이중 구현 없음 — P4·P21 완료 기준에 "d 불변" 한 줄
- **이미지 `aiNote`**: 화면 즉시 = `fieldRules.ts`(limits `imageNoteMaxChars`) → 301자 E_RANGE·이전 값. 백엔드 최종 = `validate_design`(P2b). 자동 저장은 기존 `projects_save_design` 경로 그대로 — 새 명령 없음. 출력·DesignView·썸네일에는 안 나옴(design-format F7-3)

### 결정 6 — F10 썸네일
- **권장: canvas 에 `useFontDeps(source)`(폰트 목록·layout·주소 함수를 인자로 받음 — `fetch` 와 같은 주입 방식, canvas→domain 그대로) 를 두고 4곳이 같이 쓴다. 썸네일 부품 `ProjectThumb`(projects_open → DesignView, live 플래그, 실패·손상은 회색 그대로)은 features/projects 에 두고 index 로 내보내 홈 최근 목록이 쓴다** [제안]
  - 근거: 사용처가 2 → 4(generate·editor·projects·home)로 늘어 s4-review §5 의 "세 번째 사용처" 조건이 F9 보다 먼저 온다. 폰트 목록 → 주소·폰트 버전은 R5 의 canvas 개념이라 "무엇이 바뀔 때"가 canvas 와 같다. 타입은 canvas 안 구조 타입(`{family, source, files:[{weight, asset}]}`)으로 받아 ipc 타입 import 를 피한다. 로그는 부르는 쪽이 넘긴 함수 안(`asAppError(e, scope)`)
  - 얻는 것: 새 모듈·D2 변경 없음, 복사본 0. 포기하는 것: 부르는 쪽마다 `{list: fonts.list, layout: fonts.layout, assetUrl}` 한 줄
  - 대안 B: 새 화면 층 `src/preview/`(ipc+canvas 의존, useLayoutDeps·ProjectThumb). 얻는 것: 주입 없이 바로 ipc. 포기하는 것: D2 경계 변경·eslint 규칙·안내 파일 1개 추가
  - 대안 C: 목록 응답에 시안 포함(projects_list 계약 변경) — s4-review §13-3 에서 사용자가 "카드가 projects_open" 으로 확정 → 기각
- 성능: 카드마다 open(design ≤4MiB) + 레이아웃 1회. 도입 조건(s4 §6): 프로젝트 50개 초과에서 목록이 느리면 PNG 썸네일 캐시(단계 6 raster) [추정 — 실측 안 함]. 열기의 복구 쓰기(open_and_repair)는 썸네일에서도 일어날 수 있다 — 문서화된 복구라 그대로 둔다
- 홈 최근 목록 썸네일: spec 홈 절에는 썸네일 글이 없고 승인 목업(prototype/index.html `#recent .thumb`)과 지금 코드 자리(회색)에 있다 [실측]. 같은 부품을 쓰므로 함께 한다 [제안 — 메인 결정 M5]

### 결정 7 — 단계 5 가 의존하는 렌더 결정(render.md)
| 항목 | 단계 5 의 의존 | 상태 |
|---|---|---|
| R1 화면 = SVG, 레이아웃 = Rust `fonts_layout`, 선택·핸들 = HTML 오버레이 | Stage 오버레이·드래그 중 재호출 없음 | 확정·구현됨 [실측 canvas] |
| R1 "입력이 바뀌는 때만 호출(이동·회전은 안 부름)" | 드래그 성능 | 메모 키에 x·y 없음 [실측] |
| R2 h = 최소 높이·fallback 파생값 | fitHeight·대체 폰트 표시 | 레이아웃이 이미 줌 [실측] |
| R5 레이아웃 메모 LRU 500·fontVersion | 속성 칸 글자 입력마다 호출 | 구현됨 [실측]. 입력 중 매 글자 호출 → 16ms 넘으면 Debug 로그(R4). WASM 은 R6 도입 조건(p95 > 16ms) 그대로 |
| R1 "진행폭 0.5px 비교(단계 4)" | 선택 테두리 정렬에는 무관, T9.8 에 관계 | 결과 기록 못 찾음 [모름] — linux-release §L7 확인 목록에 있음. 단계 6 착수 전 확인 |
| R4 출력 | T8.1 "출력에 같은 값" | **단계 6**. 단계 5 는 저장값까지만 확인 가능 → F8 상태 줄은 `완료(단계 5 — 출력 일치는 단계 6 T9.8)` 꼴 [제안] |

## 2. 의존 방향 (변경 없음)
- 백엔드: `jobs → (ai, settings 읽기, presets, templates, assets, core)` · `projects → (storage, core)` 그대로. **새 가로 의존 0**. F7 의 시안·프리셋은 화면이 jobs 에 넘기고, 결과 저장은 화면이 projects 에 넘긴다
- 화면: `shell → features → (ipc, ui, canvas, domain)` · `canvas → domain`. 추가되는 feature 간 import(index 만): editor → generate(FailPanel·ProviderField) · editor/projects/home/generate → canvas(useFontDeps) · home → projects(ProjectThumb) · editor → settings(useAiOverview, 이미 index 에 있음 [실측])
- 저장 형식: chat.json·undo.json 새 내용 + design.json 이미지 선택 필드 `aiNote`(v 안 올림) — design-format F7 절. project.json 불변

## 3. 명령·IPC 계약 (새 4개, 기존 불변)
| 명령 | 소속 | 입력 | 반환 | 오류 |
|---|---|---|---|---|
| `jobs_edit` | jobs/commands.rs | `{projectId, preset, design, message, selected?, provider, authOverride?}`, Channel (구현: 요청에 `choice?` 추가 — 이번 요청만 모델·강도, 2026-12-10) | 작업 ID | E_REQUIRED·E_RANGE·E_FORMAT·E_TOO_MANY·(이벤트) F6 9종 |
| `projects_history` | projects/edit.rs | `id` | `{chat:ChatEntry[], canUndo}` 또는 null | E_FILE_BROKEN(project.json) |
| `projects_record_edit` | projects/edit.rs | `id, {user, provider:{id,name}, result: {ok:{before,after,summary}} \| {failed:{code,message}}}` (구현: 평평한 태그 모양 `{result:"ok"\|"failed"\|"notApplied", user, provider:{id,name}, before?, after?, summary?, code?, message?}`, design-format F7-4) | ProjectMeta 또는 null | E_FORMAT·E_RANGE(검증)·E_SAVE(ok 의 undo·design 쓰기만, F7-4) |
| `projects_undo` | projects/edit.rs | `id` | `{design}`, 없는 id·되돌릴 것 없음은 null [제안] (구현: 되돌린 Design 자체를 반환, 없으면 null) | E_FORMAT(undo 검증)·E_SAVE |
- 이벤트 추가: `{type:"edited"; provider:{id,name}; design:Design; changes:DesignChange[]; skipped:number}` (ipc/jobs.ts 손 타입, DesignChange 는 ts-rs) (구현: `{type:"edited", provider, design, changes, skipped}` — 초안과 같음)
- 취소는 기존 `jobs_cancel` 공용(새 명령 아님)
- **구현과 다른 점(2026-12-10 기록, 위 표·문장은 초안 그대로 둠)**
  - `jobs_edit` 요청 = `{projectId, preset, design, message, selected?, provider, authOverride?, choice?}`. `choice` = 이번 요청만 모델·강도(결정 4 의 "모델·강도 = 제공자 설정값, 편집기에 바꾸는 칸 없음"은 이 범위에서 대체됨, 2026-12-10)
  - 편집기 배치 변경: 왼쪽 = 전체 AI 대화, 오른쪽 = 요소 목록 + 속성(2026-12-10 사용자 확정). 결정 3 표의 "왼쪽 위 레이어/아래 대화·오른쪽 속성"은 대체됨
  - 추가 작업: P30(jobs_edit `choice`)·P31(대화 입력칸 모델 칩)·P32(빈 대화 예시 요청 버튼)
  - P27 실측: 수정 중앙값 7.9초(≤ 30초 기준 충족, `#[ignore]` 실측)
- 확인 문구(messages 새 키): `I_EDIT_PARTIAL`(일부 변경을 적용하지 못했습니다)·`I_EDIT_OVERWRITE`(편집 중 변경이 있습니다. AI 결과로 덮어쓸까요?)·`I_EDIT_UNDO_CONFIRM`(AI 수정 직전으로 돌아갑니다. 그 뒤의 직접 편집도 함께 취소됩니다)·`I_EDIT_IMG_NOTE`(#imgNote, 목업 문구 "이미지는 설명 글로 바꿔 전달됩니다." — spec 칸 없음, §8)·`L_EDIT_NO_CHANGE`(변경 없음)·`L_EDIT_NOT_APPLIED`(적용 안 함)·`L_EDIT_MORE`(외 {n}건)·요약 조각 키
- **limits 새 키(확정안 5개)**: `editMessageMaxChars` 1000(spec F7) · `chatLinesMax` 500(M4, spec 가정 "줄 단위" — 항목 = 2줄) · `chatReplyMaxChars` 500([제안], 요약·실패 문구 자름) · `imageNoteMaxChars` 300(spec F8 메인 결정) · `editOpsMax` 1000(M4, 넘으면 형식 오류). chat 파일 바이트 상한 4MiB 는 projects 상수(limits 아님, F7-1)

## 4. 발주 분할표 (1건 = 완료 기준 1개, 수정 파일 ≤5, ts-rs 생성물 `domain/gen/*.ts` 는 세지 않음 — s4 관례)
선행(메인·documenter): ① ~~질문 1~5 답 → spec F7·F8 보강~~ 끝(2026-12-09 spec 갱신) ② design-format.md F7 절 — 초안 씀(architect 2026-12-09), 메인 승인·열린 질문 F7-Q2~Q4 결정 필요(Q1 해소) ③ 안내 파일 갱신 초안(editor·canvas·jobs·projects·core·home·features/projects) — 이 문서 §1 표 기준 ④ ~~limits 키 이름~~ §3 의 5개로 확정안. ∥ = 앞 건과 병렬 가능

| 순서 | 발주 | 파일 | 완료 기준 | 테스트 |
|---|---|---|---|---|
| P1 | limits 키 | shared/limits.json · core limits.rs · domain/limits.ts(타입이 손이면) | 새 키 5개(§3), `check_all`·domain 키 일치 테스트 통과 | 규약 |
| P2 | core 기록 형식 | core history.rs · lib.rs(ts_gen) · fixtures chat/v1/basic.json(ok·failed·E_CANCELLED·notApplied 항목) · fixtures undo/v1/basic.json · domain/index.ts | design-format F7-1·F7-2 모양 fixture 왕복·v 검사, `push_entry` 줄 수(항목×2) 500 초과 → 맨 앞 항목째 버림, `result` 3종 왕복, user 1~1000·code 형식·reply 500자 자름, undo canvas 불일치 판정 | T7.2·T7.3·T7.11(형식)·T10.1 기반 |
| P2a ∥ | core 이미지 설명 필드 | core design.rs(`ImageProps.ai_note`, `#[ts(optional)]`) · template.rs(`from_design` 이 지움) · from_ai.rs · brand.rs · jobs/assign.rs(구조체 리터럴 `ai_note: None` 만) | 기존 v1 fixture 무수정 왕복, aiNote 있는 시안 왕복, 템플릿 저장 때 사라짐, AI 생성 경로에 없음, `domain/gen` 이 `aiNote?: string` | T8.6(저장·출력 미포함 기반) |
| P2b | core 설명 검증 + 저장 명령 직접 호출 | core validate_design.rs · fixtures design/v1/image-note.json · projects/commands_tests.rs | 0·300자 통과, 301자 E_RANGE(코드 포인트 셈 — 한글·이모지 경계), fixture 검증 통과, `projects_save_design` 직접 호출로 X·Y −16385·32769·글자 크기 0·2001·텍스트 501·설명 301·HEX 오류 거부(spec F8 무결성) | T8.6(301 백엔드)·T8.8(백엔드) |
| P3 ∥ | core 수정 와이어 | core edit_wire.rs · lib.rs · shared/ai/edit.schema.json · fixtures ai-wire/edit-*.json | 코드펜스·잡음 추출, set/add/remove 파싱, 단계별 형식 오류, 스키마 키 == 와이어 구조체, editOpsMax | T7.1 기반·형식 오류 |
| P4 | core apply_ops | core apply_ops.rs · from_ai.rs(요소 변환 pub(crate)) · from_ai_tests.rs(테스트 분리, L-9) · lib.rs | clamp·기본색·자름, 없는 id → skipped, add 의 첨부 번호 범위 밖 버림·새 ID 시드, set 의 `aiNote` 무시(기존 설명 보존), path w·h set → d 불변, 결과 validate_design 통과 | T7.4 기반 |
| P5 ∥ | core 변경 요약 | core diff.rs(DesignChange ts-rs) · lib.rs · domain/index.ts | spec 예시(제목 72→96·가격 #E60012) → 구조 값 2개, add·remove·move·text·font | T7.1 기반 |
| P6 ∥ | jobs 수명 일반화(이동) | jobs/lifecycle.rs · commands.rs · mod.rs | `Slot`·`providers()`·`spawn_job`·클로저 run_job, 생성 기존 테스트 전부 그대로 통과 | 회귀(T5·T6) |
| P7 | jobs 재요청 루프 추출 | jobs/attempts.rs · generate.rs · mod.rs | generate 가 attempts 사용, generate_*_tests 무수정 통과, attempts 단위 테스트(2회 → E_BAD_RESPONSE·재요청 전 취소) | T6.3 회귀 |
| P8 ∥ | jobs 수정 프롬프트 | jobs/edit_prompt.rs · edit_prompt_tests.rs · mod.rs | 시안 ID 포함·선택 id 줄·문장 JSON 안·이미지 줄 = `aiNote`(있으면, JSON 문자열 안) 또는 역할·크기만·이미지 파일/경로/자산 키/원래 파일 이름/API 키 없음·256KiB | T7.7·T7.1 기반 |
| P9 | jobs 수정 흐름 | jobs/edit.rs · edit_tests.rs · events.rs · mod.rs | Run 대역: 정상 → Edited(design·changes), 실패 9종 → failed(시안 없음), skipped>0, 형식 오류 2회 → E_BAD_RESPONSE, 시안 검증 실패 Refused, 대역이 받은 요청에 설명 글이 있고 첨부 파일 인자·이미지 경로 없음 | T7.1·T7.3·T7.4·T7.7(백엔드) |
| P10 | jobs_edit 명령 | jobs/commands.rs · commands_tests.rs · lib.rs | 직접 호출 경계 검사: 문장 0(공백만)·1·1000·1001 → E_REQUIRED/통과/통과/E_RANGE, 선택 요소 id 가 시안에 없음 → E_FORMAT, 제공자 사용 불가 → E_PROVIDER_UNUSABLE, authOverride, 가짜 CLI 이벤트 순서, `jobs_cancel` → 1초 안 cancelled·남은 프로세스 0, 생성 중이면 E_TOO_MANY | T7.3·T7.6·T7.8(백엔드)·T6.2 회귀 |
| P11 ∥ | projects 기록 저장소 | projects/history.rs · history_tests.rs · store.rs(`lock`·`path`·`existing_meta` pub(super)만) · mod.rs | design-format F7-5 표 전부: chat 추가·상한 버림·손상 → 빈 기록+다음 쓰기 때 `.bad`·큰 v → 쓰기 건너뜀, undo 쓰기/읽기/지움·손상·canvas 불일치 → canUndo=false, 파일 4MiB 상한 | T10.1(기록)·T7.2·T7.3 기반 |
| P12 | projects 수정 명령 | projects/edit.rs · edit_tests.rs · commands.rs(reapply 가 undo 지움) · mod.rs · lib.rs | F7-4 표 전부: ok 쓰기 순서(undo→design→chat→project)·①② 실패 E_SAVE·③④ 실패 WARN 성공, 변경 0 = chat+lastProvider 만, failed(E_CANCELLED 포함)·notApplied = chat 만·lastProvider·undo 불변, 직접 호출 검증(user·code·before/after), undo 정확 복원·1단계·지움, 재적용 뒤 canUndo=false | T7.2·T7.3·T7.11·T7.12(백엔드)·T10.6 회귀 |
| P13 | ipc | ipc/jobs.ts · ipc/projects.ts · ipc.jobs.test.ts · ipc.projects.test.ts | 명령 이름·인자(record_edit `result` 3종)·edited 이벤트·구독 해제 | 규약 |
| P14 ∥ | canvas 공용 폰트 의존 + 요소 표식 | canvas/fontDeps.ts · canvas/index.ts · fontDeps.test.ts · DesignView.tsx · DesignView.test.tsx | `useFontDeps(source)` 이 기존 useLayoutDeps 와 같은 버전·주소, `<g data-el>`, aiNote 있는 시안을 그려도 SVG 에 설명 문자열 없음, 상자보다 큰 path 도 clip 없이 다 그림, 글자 단위 대체 폰트 fixture(`layout/fallback_han_emoji`) 그대로, ipc import 0(lint) | 규약·T8.6(화면 출력 미포함)·T8.7(화면)·T8.9 회귀 |
| P15 | 복사본 제거(기계적, effort medium) | editor/useLayoutDeps.ts(삭제) · generate/useLayoutDeps.ts(삭제) · GenerateScreen.tsx · EditorScreen.tsx · generate/screen.test.tsx | 두 화면이 canvas `useFontDeps` 사용, 기존 테스트 통과 | 회귀 |
| P16 | editor 사전 분할(이동, effort medium) | EditorScreen.tsx · useProject.ts · ReapplyDialog.tsx | editor.test.tsx 무수정 통과, EditorScreen ≤ 120줄 | 회귀(T4.2·T10.6) |
| P17 ∥ | 자동 저장 늦은 응답·run | useAutosave.ts · autosave.test.ts | 이전 saver 늦은 성공이 새 상태를 안 덮음, `run(action)` 이 진행 중 저장 뒤 실행·대기 변경 버림, 기존 경계값 그대로 | T10.2·T10.1(화면) |
| P18 ∥ | 안전 여백 판정 | domain/safeArea.ts · domain/index.ts · domain.test.ts | `safe-area/cases.json` 전부 Rust 와 같은 결과 | T8.5 기반 |
| P19 | 편집 상태(순수) | editorState.ts · fieldRules.ts · fitHeight.ts · state.test.ts | W·H 0·1·32768·32769, X·Y·글자 크기 경계, 숫자 아님 → E_RANGE·이전 값, X·Y −16385·32769·글자 크기 0·2001·텍스트 501 → E_RANGE, HEX E_FORMAT, `aiNote` 300 통과·301 E_RANGE·이전 값(코드 포인트)·공백만 → 필드 삭제, 높이 늘리기만·clamp, rev 증가 | T8.2·T8.4·T8.6·T8.8(순수) |
| P20 | 캔버스 선택·드래그·툴팁 | Stage.tsx · geometry.ts · Stage.module.css · stage.test.tsx | 클릭 선택·테두리, 배율 0.5 에서 드래그 (dx,dy) → 정수 좌표·clamp, 회전 요소 외접 상자, 침범 요소 표시(편집 허용), 설명 있는 이미지에 마우스 올림 → 툴팁에 설명·설명 없으면 툴팁 없음 | T8.3·T8.5·T8.6(툴팁) |
| P21 | 속성·레이어 | PropsPanel.tsx · LayersList.tsx · Panels.module.css · props.test.tsx | 속성 8종 표시·수정 → onChange 값, 폰트 굵기 목록 = 폰트 목록, 대체 폰트 표식, 이미지 선택 때만 `AI에 전할 설명` 칸, path W·H 수정 → d 불변(경로보다 작은 상자도 허용), 레이어 = 배열 역순 표시만 | T8.1·T8.2·T8.6(화면 칸)·T8.7·T8.9(표식) |
| P22 | F8 조립 | EditorScreen.tsx · useEditor.ts · Editor.module.css · editor.test.tsx | 속성 편집 → 화면 반영 → saveDesign 에 같은 값(1초 안, `aiNote` 포함), 넘침 → h 확장 저장, 열기만으로는 저장 안 함 | T8.1·T8.4·T8.6(저장)·T10.1 |
| P23 | generate 부품 공개 | generate/index.ts · ProviderField.tsx(`allowAuto`) · provider.test.tsx | FailPanel·ProviderField index 공개, allowAuto=false 면 "자동" 없음. ProgressPanel 은 공개 안 함(F7 진행은 경과 초+취소만 → P25 EditProgress) | 규약·T6.1 회귀 |
| P24 | F7 상태·요약 | useEditJob.ts · summary.ts · shared/messages.ko.json · editJob.test.ts | 정상 → record_edit `ok` 1회(before·after·summary), 실패 → 시안 불변·record_edit `failed`(code·message), 취소(버튼·이탈) → `jobs.cancel`·시안 불변·record_edit `failed` E_CANCELLED·문장 입력칸 유지(이탈은 기다리지 않고 보냄), 덮어쓰기 "아니오" → 결과 버림·record_edit `notApplied`, 변경 0 → `ok`(undo 그대로)·수정 중 직접 편집 있으면 적용 안 함(F7-Q3 권장), summary = 변경 5개 + `외 <n>건`·0개 `변경 없음`, skipped → 부분 안내, rev 바뀜 → 확인 필요 상태, 경과 초 = 시작 시각 기준 | T7.1·T7.3·T7.4·T7.5·T7.6·T7.10·T7.11(순수) |
| P25 | 대화 칸 | ChatPane.tsx · EditProgress.tsx · Chat.module.css · chat.test.tsx | 문장 0·1·1000·1001(빈 문장·1001 보내기 비활성/E_RANGE), 작업 중 보내기 비활성, 기본 제공자 = lastProvider(사용 가능) → F2 기본 → 없음 E_NO_PROVIDER + 설정 열기, #imgNote = 이미지 요소 있을 때(제공자 무관), 기록 표시(성공·실패·취소 `<이름>: E_CANCELLED: <문구>`·`<이름>: 적용 안 함`), 진행 중 경과 초 갱신 + 취소 버튼 → onCancel, 실패 = FailPanel 버튼 | T7.1·T7.3·T7.6·T7.8·T7.9·T7.11(화면) |
| P26 | F7 조립·되돌리기 | EditorScreen.tsx · useEditor.ts · useProject.ts(history 불러오기) · EditConfirm.tsx · undo.test.tsx | 결과 적용 = saver.run(record), 덮어쓰기 확인, 되돌리기 확인 → projects.undo → 그 뒤 직접 편집 포함 복원·버튼 비활성, 다시 연 뒤 canUndo 로 되돌리기 가능, 작업 중 되돌리기·재적용·보내기 비활성, 재적용 뒤 되돌리기 꺼짐, 이탈 때 취소 | T7.2·T7.5·T7.12 |
| P27 | F7 30초 실측(+runner 실행) | jobs/real_cli_edit_bench.rs · mod.rs | claude(모델 CLI 기본값·강도 낮음, 요소 3개 이상 시안, spec 예시 문장) 수정 5회 중앙값 ≤ 30초, ai-cli.md 기록 | F7 완료 기준 |
| P28 ∥ | 프로젝트 썸네일 | features/projects/ProjectThumb.tsx · ProjectCard.tsx · index.ts · Projects.module.css · projects.test.tsx | 카드가 open 결과를 DesignView 로, 손상은 아이콘, 열기 실패·늦은 응답은 회색 그대로 | F10 출력 "썸네일"(spec 에 번호 없음 — T10.8 신설 제안, §8) |
| P29 | 홈 최근 썸네일 | features/home/RecentProjects.tsx · Home.module.css · HomeScreen.test.tsx | 최근 3개가 ProjectThumb 사용, T10.7 그대로 | T10.7 회귀·T10.8 |

- 의존: P1 → P2·P2b·P3·P10·P19 · P2a → P2b · P2a → P4(from_ai.rs 같은 파일, 순차) · P2a → P8·P19 · P3 → P4 → P9 · P5 → P9 · P6 → P7 → P9 → P10 · P8 → P9 · P2 → P11 → P12 · P10·P12 → P13 · P14 → P15 → P16 → (P19~P22) · P17·P18 → P20·P22 · P19 → P20·P21 → P22 · P13·P22·P23 → P24 → P25 → P26 → P27 · P14 → P28 → P29 (P28·P29 는 F8 과 독립, P15 뒤 아무 때나)
- 수정 파일 수: 모든 발주 ≤5(ts-rs 생성물 제외) — P2·P2a·P12·P14·P15·P26 이 5개로 상한. 더 붙일 일이 생기면 그 발주를 나눈다
- 순서 이유: F8(P14~P22)은 백엔드 수정이 없어 P1~P12 와 나란히 갈 수 있다. F7 화면(P24~)은 F8 의 reducer·selection 위에 얹는다
- F 완료 판정: F8 = P22 뒤(출력 일치 T8.1·출력 파일의 설명 미포함 T8.6 은 단계 6) · F7 = P26 + P27 · F10 예외 해소 = P28·P29 뒤 F10 상태 줄에서 예외 문구 삭제

### 4-1. 명세 테스트 → 발주 매핑
| 테스트 | 백엔드 | 화면(순수·부품) | 조립 | 남는 것 |
|---|---|---|---|---|
| T7.1 정상 수정·기록 | P3·P5·P8·P9 | P24·P25 | P26 | — |
| T7.2 되돌리기(다시 연 뒤 포함) | P2·P11·P12 | — | P26 | — |
| T7.3 실패 → 캔버스 불변·실패 기록 | P9·P10(불변) · P2·P11·P12(실패 기록 저장) | P24(record failed)·P25(실패 줄) | P26 | — |
| T7.4 없는 요소 → 부분 안내 | P4·P9 | P24 | — | — |
| T7.5 수정 중 직접 편집 → 덮어쓰기 확인 | — | P24 | P26 | — |
| T7.6 취소 → 캔버스 불변·1초 안 종료 | P10 | P24·P25 | — | Windows 프로세스 트리 실측은 단계 7(F6 과 같음) |
| T7.7 설명이 요청에 있고 이미지 파일·경로 없음 | P8·P9 | — | — | — |
| T7.8 문장 0·1·1000·1001 | P10(직접 호출) | P25 | — | — |
| T7.9 제공자 기본값(마지막 → F2 기본 → E_NO_PROVIDER) | P10(E_PROVIDER_UNUSABLE) | P25 | — | — |
| T7.10 요약 5개 + `외 <n>건`·`변경 없음` | P5 | P24(summary.ts) | — | — |
| T7.11 기록 500줄 상한·실패·취소·적용 안 함 기록 | P2(줄 상한)·P11·P12 | P24·P25 | — | — |
| T7.12 작업 중 비활성·이탈 취소·성공 때만 lastProvider·재적용 뒤 되돌리기 꺼짐 | P12(lastProvider·재적용 지움) | P24(이탈) | P26 | — |
| T8.1 속성 편집 → 저장값 | (기존 validate_design) | P19·P21 | P22 | 출력 일치 단계 6 |
| T8.2 W·H 0·1·32768·32769 | (기존) | P19·P21 | — | — |
| T8.3 드래그 좌표 | — | P20 | — | — |
| T8.4 넘침 확장 | — | P19 | P22 | — |
| T8.5 안전 여백 침범 | — | P18·P20 | — | — |
| T8.6 설명 저장·툴팁·301 E_RANGE·출력 미포함 | P2a(저장·AI 경로 없음)·P2b(301) | P19(301)·P20(툴팁)·P21(칸)·P14(SVG 미포함) | P22(저장) | 출력 파일 미포함 단계 6 |
| T8.7 path W·H 뒤 d 그대로·자르지 않음 | P4(AI set) | P14(clip 없음)·P21(d 불변) | — | 출력 쪽 clip 없음은 단계 6 |
| T8.8 X·Y·글자 크기·텍스트·HEX·숫자 아님 경계 | P2b(직접 호출) | P19 | — | — |
| T8.9 글자 단위 대체 폰트 | (render 레이아웃 기존) | P14(회귀)·P21(표식) | P22 | — |
| F10 썸네일(T10.8 제안) | — | P14·P28 | P29 | — |
| F7 완료 기준 30초 | P27 | — | — | — |

## 5. 사전 분할·줄 수 예측
| 파일 | 지금 | 단계 5 뒤(추정) | 조치 |
|---|---|---|---|
| features/editor/EditorScreen.tsx | 208 | ~180 | P16 이동 후 기능은 새 파일 |
| features/editor/Editor.module.css | 159 | ~180 | Stage·Panels·Chat CSS 분리 |
| jobs/commands.rs | 181 | ~260 | EditRequest·accept_edit 추가, spawn 은 lifecycle 로 나가서 상쇄 |
| jobs/generate.rs | 318 | ~260 | attempts 추출로 줄어듦 |
| jobs/lifecycle.rs | 176 | ~200 | — |
| jobs/events.rs | 118 | ~160 | — |
| jobs/commands_tests.rs | 385 | ~480 | 500 닿으면 `commands_edit_tests.rs` |
| projects/store.rs | 342 | 342 | **더하지 않음** — 기록 I/O 는 history.rs. 가시성만 바꿈 |
| projects/commands.rs | 195 | ~200 | 새 명령은 edit.rs |
| core/from_ai.rs | 463(코드 214) | 코드 ~225 / 테스트 분리 | P4 에서 from_ai_tests.rs |
| core/design.rs | 207(테스트 포함) | ~220 | P2a 필드 1개 + 테스트 |
| core/validate_design.rs | 335(코드 134 + 테스트) | ~360(테스트 포함 500 안) | P2b. 500 닿으면 `tests/` 분리(core 규칙) |
| render/layout.rs | 343 | 343 | 손대지 않음 |
| lib.rs | 251 | ~255 | 명령 4줄 |

## 6. 대안 (전체)
- **안 A(권장)** — 위 §1 각 권장. 새 모듈 0, 새 가로 의존 0, 저장 형식 2개 내용 확정 + 시안 선택 필드 1개(ADR 절 1개 = design-format F7), 발주 31건
- **안 B — 최소 F7**: 되돌리기·기록을 화면 메모리에만, chat.json·undo.json·projects 새 명령 없음(P2·P11·P12 삭제, 28건). 얻는 것: 저장 형식 변경 0(되돌리기 어려운 결정 없음), 발주 3건 감소. 포기하는 것: spec F10 "대화 기록 저장"·F7 "시안·대화 기록 자동 저장"을 못 지킨다 → **명세 위반이라 기각**(되돌리기만 메모리로 하는 부분안은 질문 1)
- **안 C — 편집 상태를 백엔드가 소유**(화면은 조작 명령만 보내고 백엔드가 design 보관·저장): 얻는 것: 저장 경합 없음. 포기하는 것: 드래그마다 IPC 왕복(60fps 불가 [추정]), F8 "즉시 반영"과 충돌 → 기각

## 7. 결정된 것 (2026-12-09 사용자 답 · 메인 결정)
1. **되돌리기 보관 = undo.json 파일**(사용자 확정) — 편집 화면을 떠나거나 앱을 다시 켜도 유지. 반영: 결정 2·design-format F7-2·P2·P11·P12·P26(T7.2 "다시 연 뒤에도")
2. **AI 수정 중 = 대화 칸에 경과 초 + 취소 버튼**(사용자 확정, F6 와 같은 동작·1초 안 종료). 반영: 결정 4 취소 줄·P10·P24·P25(EditProgress 신설, ProgressPanel 공개 안 함 — P23 축소)·T7.6
3. **이미지 = 파일 대신 사용자가 쓴 설명**(사용자 확정 — 원래 선택지 둘이 아닌 셋째 안): 이미지 요소의 `AI에 전할 설명`(속성 칸 + 마우스 올림 툴팁, 0~300자 메인 결정, 출력 미포함), 비었으면 역할·크기만. jobs 는 프로젝트 폴더를 읽지 않는다(D5 예외 없음). 반영: design-format F7-3·P2a·P2b(신설)·P4·P8·P9·P14·P19·P20·P21·P22·T7.7·T8.6
4. **path W·H = 상자만**(사용자 확정, d 불변). 반영: design-format F6 줄·P4·P21
5. **실패도 대화 기록**(사용자 확정, `<제공자>: <코드>: <오류 문구>`). 2차 확정(같은 날): 취소(버튼·이탈) = `<제공자>: E_CANCELLED: <문구>`·문장은 입력칸에, 덮어쓰기 "아니오" = `<제공자>: 적용 안 함`·되돌리기·마지막 사용 제공자 그대로. 경계 거부만 열린 질문(design-format F7-Q2, 권장 기록 안 함). 반영: design-format F7-1·F7-4·P2·P12·P24·P25·T7.3·T7.11
6. **2차 확정(2026-12-09)**: 재적용 → 되돌리기 지움·버튼 끔, AI 수정 중 재적용 버튼 끔(P12·P26, T7.12) · path 상자를 경로보다 작게 해도 자르지 않음(화면·출력 같음, P14·P21, T8.7) · spec 가정: 기록 500 = 줄 단위(`chatLinesMax`), `변경 없음` = 성공·undo 그대로, 템플릿 저장 때 설명 지움(P2a), AI 는 설명을 못 바꿈(P4) · 무결성: `jobs_edit` 선택 요소 id 가 시안에 없으면 **E_FORMAT**(1차 안 "무시 + INFO" 폐기, P10), 명령 직접 호출도 같은 검사(P2b·P10·P12)

### 메인 결정 M1~M6 — 모두 채택(2026-12-09, spec F7 에 "메인 결정"으로 들어감)
- M1 덮어쓰기 "예" 때 되돌리기 대상 = 적용 직전(직접 편집 포함) 시안
- M2 요약 = 변경 5개까지 + `외 <n>건`
- M3 ops 0개·전부 건너뜀 = 성공, 기록 `<제공자>: 변경 없음`, 되돌리기 상태 그대로(+ 수정 중 직접 편집이 있으면 적용 안 함 — F7-Q3 권장, 미확정)
- M4 `chatLinesMax` 500(줄 단위)·오래된 것부터 버림, `editOpsMax` 1000
- M5 홈 최근 목록 썸네일도 이번에(P29)
- M6 F7 작업 중 되돌리기·재적용 비활성, 편집 화면 이탈 = 작업 취소
- 추가 메인 결정: 설명 길이 0~300자(`imageNoteMaxChars`)

## 8. open issues · 확인 못 한 것
- render.md "진행폭 0.5px 비교(단계 4)" 결과 기록을 찾지 못했다 [모름] — T9.8 전(단계 6 착수)에 확인
- 프로젝트 50개에서 썸네일 열기·레이아웃 시간 실측 안 함 [추정] — P28 완료 기준에 측정 줄을 넣을지 메인 판단
- F7 30초(5회 중앙값)는 시안 1개 수정이라 생성(3안 40.1초)보다 짧을 것 [추정] — P27 이 실측
- codex·agy 의 수정 응답 형식·스키마 강제 [모름] — 생성과 같이 단계 7 Windows 실측
- `projects_undo` 의 "되돌릴 것 없음" 반환(null vs 오류)은 P12 발주 때 확정 [제안 null]
- design-format F7-Q2~Q4(경계 거부 기록·변경 0 + 직접 편집·`chatReplyMaxChars`/4MiB 값) — P2 발주 전에 정해야 한다(Q2 를 "기록"으로 정하면 provider 가 없는 E_NO_PROVIDER 항목 모양이 필요해 P2 가 바뀐다)
- spec 칸 공백: F10 썸네일 테스트 번호 없음([제안] T10.8). #imgNote 조건·대화 기록 단위는 spec 2차 갱신으로 해소
- P2a 가 jobs/assign.rs(앱 크레이트)를 한 줄 고친다 — core 필드 추가가 워크스페이스 빌드를 깨지 않게 같은 발주에 둠. assign.rs 본문은 읽지 않음([실측] 리터럴 위치 grep 만)
- 읽지 않은 것: prototype/editor.html 의 스크립트 본문(L250~)·projects.html 본문, generate 의 ProgressPanel·JobArea 본문, ui/Modal 본문, settings aiStore, ai `run.rs`·`select.rs` 본문(시그니처는 lifecycle·generate 의 사용처로만 확인), core diff 에 필요한 role 라벨 문구 위치
- `folder-check.py` 결과는 발주에 없어 쓰지 않았다
