# 단계 4 끝 구조 점검 (초안, architect 2026-12-09)

> 근거: docs/structure.md · docs/design/baseline.md D2·D3·D5·D6·D6-1 · docs/nav-drafts/s4-structure.md · docs/nav-drafts/linux-release.md §3·§5 · 모듈 CLAUDE.md 23개 · 코드(줄 수·import/use·함수 길이 스크립트 실측, 일부 Read) · `git log`
> 표시: `[실측]` 명령·파일 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준. 코드는 고치지 않았다.
> 줄 수 셈: `wc -l` 기준. Rust 인라인 테스트(`#[cfg(test)] mod … {`)가 있는 파일은 "코드 줄 / 전체 줄"로 나눠 적는다.

## 0. 결론 (먼저 읽을 것)
- **심각도 높음 3개**. 의존 방향 위반은 백엔드·화면 모두 **0건** [실측 §2].
- **N1~N5 는 이미 코드에 들어가 있다** [실측 커밋 123fe40 N1 · faf6613·972ed30·143fcbc N1b · 6a8e58f N2 · debf60c N3 · d5f4c68 N4 · `messages.ko.json:226` N5 문구 · 설정 창 `keyLocked`·`L_AI_KEY_UNLOCK`(N1c)]. 그런데 로드맵 16행은 `대기`이고, spec F2 상태 줄은 "Linux 구현 남음 N1~N5"라고 적혀 있다. 그래서 "N1~N5 전에 필수"로 남는 것은 **완료 확인과 문서 상태 갱신 하나**뿐이다(V-1). 구조 쪽에서 N 을 막는 것은 없다.
- 실제로 비싼 문제는 **단계 5(F8·F7) 첫 발주**에 걸린다. projects/commands.rs 350·jobs/commands.rs 344·generate_tests.rs 500 이 F7 이 손댈 자리다(V-2·V-3). 공용화 1순위는 `Modal` 이다. F7·F8 이 확인창 2개를 더 만들기 때문이다(§5).

## 1. 줄 수 실측 [실측 `wc -l` + 스크래치 스크립트]
| 파일 | 코드/전체 | 상한 | 상태 | 다음에 손댈 일 |
|---|---|---|---|---|
| src-tauri/src/jobs/generate_tests.rs | 500/500 | 500 | **닿음** | F7 테스트·생성 회귀 테스트 |
| src-tauri/src/projects/commands.rs | 350/350 | 350 | **닿음** | F7 대화 기록 저장·F8 저장 경계 |
| src-tauri/src/jobs/commands.rs | 344/344 | 350 | 6줄 남음 | F7 `jobs_edit`(가칭) 명령 |
| src-tauri/src/presets/mod.rs | 345/345 | 350 | 5줄 남음 | 단계 5 예정 없음 |
| src-tauri/crates/render/src/layout.rs | 343/343 | 350 | 7줄 남음 | F8 텍스트 넘침 자동 확장(T8.4)이면 손댈 수 있음 [추정] |
| src-tauri/src/projects/store.rs | 342/342 | 350 | 8줄 남음 | F7 chat.json 이 여기로 오면 넘침 |
| src-tauri/src/assets/mod.rs | 331/331 | 350 | — | V2 |
| src-tauri/src/jobs/generate.rs | 329/329 | 350 | — | F7 이 정규화 공유 |
| src-tauri/src/error.rs | 215/350 | 350 | 전체로는 닿음(테스트 L216~) | F9 코드 2개 이상(E_PATH_TOO_LONG·E_NAME_TOO_LONG) |
| src-tauri/src/settings/commands.rs | 292/292 | 350 | 여유 — Note 의 "350 닿음"은 지금 사실과 다름 | — |
| src-tauri/src/fonts/store.rs | 296/492 | 350 | 인라인 테스트 196줄 | 단계 5 예정 없음 |
| src-tauri/src/ai/status.rs | 247/463 | 350 | 인라인 테스트 216줄 | 단계 5 예정 없음 |
| app/src/features/generate/Generate.module.css | 291 | 300 | 9줄 남음 | 생성 화면 스타일 |
| 인라인 테스트 포함 전체 350 초과(코드는 350 안) | smoke 295/471 · core validate 257/473 · render svg_limits 242/446 · svg_clean 241/465 · presets/logos 240/392 · presets/store 239/488 · core from_ai 214/463 · storage/assets 199/430 · core refit 187/376 · validate_design 164/365 · conform 130/385 | 350 | D6 "길면 tests.rs 로" 대상 | from_ai·validate_design 은 F7·F8 이 손댐 |

함수 길이(근사 스크립트, 테스트 제외) [실측]: `lib.rs:39 run` 101 · `core/validate_design.rs:51 validate_design` 76 · `jobs/generate.rs:140 prepare` 71 · `features/presets/PresetsScreen.tsx:10 usePresets` 55 · `settings/commands.rs:231 build` 51 · (`jobs/real_cli_bench.rs:42` 79 는 `#[ignore]` 측정 테스트). 컴포넌트 80줄 초과는 못 찾음(화살표 컴포넌트는 덜 잡혔을 수 있음 [추정]).

## 2. 의존 방향 점검 [실측 스크래치 스크립트: `crate::` use·그룹 use / 상대 import]
- 백엔드 실제 간선(인라인 테스트 제외): ai→error·platform·redact · assets→error·platform·storage · fonts→error·storage · jobs→ai·assets·error·settings·presets·templates·logging · presets→error·storage · projects→error·storage · settings→ai·error·storage(platform 은 테스트만) · smoke→error·storage · storage→error · templates→error·storage · update→error · logging→redact. **D3 표와 `jobs → settings(읽기)` 추가 절과 모두 맞다.** jobs→logging(`job_scope`)은 D3 표에 없지만 src-tauri CLAUDE.md 가 명시한 공통 기반이라 문제로 보지 않는다
- projects 는 presets·jobs·assets·templates 를 import 하지 않는다(s4 §1 안 A 그대로). 다만 `projects/store.rs:24` 가 `"presets"` 폴더 이름을 직접 가진다(아래 L-6)
- OS 분기: platform 밖 `cfg(unix)` 는 storage/assets.rs:401·storage/tmp.rs:96,116,159·projects 테스트 2곳이다. 모두 테스트 본문이라 허용된 예외다
- 화면: shell→features(index만)·ipc·ui · features→ipc·ui·domain·canvas·settings(index) · canvas→domain · ipc→domain · ui→shared JSON. **D2·eslint 규칙과 맞다.** 다른 feature 내부 import 0건
- platform 파일 나누기는 linux-release §3 안 B 그대로다(`linux.rs` 261·`linux_cred.rs` 291·`other.rs` 99/300·`mod.rs` 231/309) [실측]

## 3. 위반·지적 표
심각도: 높음 = 다음 단계 첫 발주가 막히거나 계획이 틀어짐 · 중간 = 다음 단계 안에 비용이 생김 · 낮음 = 기록만(시나리오가 약해 지적으로 세지 않음)

| # | 파일:줄 | 규칙 | 심각도 | 비싸지는 변경(시나리오) | 제안 |
|---|---|---|---|---|---|
| V-1 | docs/roadmap.md:16 · docs/spec/popeditor.md:71(F2 상태) | 계획 문서와 코드 불일치 | **높음** | 메인이 문서대로 N1 을 다시 발주하면 implementer 가 이미 있는 `linux_cred.rs`·잠금 풀기 명령을 다시 쓰거나 충돌한다 | runner 가 N1~N5 완료 기준(§5 표)을 실행해 확인 → 메인이 로드맵 16행·F2 상태 줄 갱신. 남은 것만 다시 정리 |
| V-2 | src-tauri/src/projects/commands.rs:1-350 | 파일 350 · 안내 파일 "더 늘리지 말 것" | **높음**(단계 5) | F7 "대화 기록 자동 저장"과 마지막 사용 제공자 갱신이 projects 명령을 더한다. 지금 상태면 첫 발주가 `분할 필요`로 돌아온다 | 생성 흐름 `create`·`precheck`·`logo_keys`·`default_name`(L133~295, 약 160줄)을 `projects/create.rs` 로 옮긴다. 공개 진입점 불변(§4) |
| V-3 | src-tauri/src/jobs/commands.rs:1-344 · jobs/generate_tests.rs(500) | 파일 350 · 테스트 500 | **높음**(단계 5) | F7 대화 수정은 같은 작업 자리(JobStore)·제공자 재료 읽기(`gather` 의 rows·order·auth·keys·choices)·이벤트 송신을 쓴다. 이 둘을 commands.rs 에 두면 넘친다. 테스트는 한 줄도 더할 곳이 없다 | `gather` 의 제공자 부분과 `key_state`·`run_job`·`send`·`failed`·`clip` 을 `jobs/lifecycle.rs`(작업 자리·제공자 재료·이벤트)로 분리한다. 새 테스트는 `edit_tests.rs` 처럼 흐름별 파일로 둔다. 공개 진입점 불변 |
| V-4 | features/projects/RenameDialog.tsx:42 · features/editor/SaveTemplateDialog.tsx:24 · features/settings/SettingsDialog.tsx:42 | 복사본(shortcut) · D2 ui "두 화면 이상이면 올림" | 중간 | F7 확인창 2개(덮어쓰기·되돌리기)와 F8 이 4·5번째 포커스 가두기를 만든다. 이미 두 사본이 갈라졌다(projects 만 input `select()`) [실측 diff]. 접근성 수정 하나가 3~5곳에 퍼진다 | `ui/Modal.tsx`+`ui/Modal.module.css`(react·Icon 만, ipc 없음). 첫 포커스 `select` 여부는 prop. SettingsDialog 는 손대지 않아도 됨(자체 tabIndex 틀) |
| V-5 | src-tauri/src/{assets/mod.rs:43, templates/mod.rs:185, fonts/layout.rs:98, projects/commands.rs:339, presets/mod.rs:317, jobs/generate.rs:305} + core validate.rs:44·validate_design.rs:37·refit.rs:27 | 단일 원천은 지켰으나 읽는 함수가 9벌 | 중간 | limits.json 키 이름 하나를 바꾸면 런타임 `expect` 패닉이 난다. 테스트가 그 경로를 안 타면 명령 실행 때 앱 스레드가 패닉한다. 반환형도 usize·u64·String 으로 제각각이고 templates 는 매번 다시 파싱한다. F8(범위 검사)·F9(DPI·JPG 품질)가 키를 더할 때마다 같은 실수 지점이 생긴다 | core 에 `limits.rs`(serde 구조체 하나, 모든 키 필드, `OnceLock`) — core 는 이미 limits.json 을 임베드하고 앱 전 모듈이 core 를 의존한다. 키 누락은 core 테스트 1개가 잡는다. 바꾸는 시점: F8 첫 범위 발주와 함께 |
| V-6 | features/home/ (CLAUDE.md 없음) | D9 모듈 안내 파일 · `FABLE_REQUIRE_FOLDER_MD` 켬 | 중간 | V-7 의 toError 공용화나 홈 수정 발주가 게이트에서 "상위에 안내 파일 없음"으로 거부될 수 있다 [추정 — 게이트 동작은 확인 안 함] | 메인이 `features/home/CLAUDE.md` 작성(§8 초안) |
| V-7 | features/{projects/ProjectsScreen.tsx:10, editor/EditorScreen.tsx:13, home/RecentProjects.tsx:14, generate/useGenerateJob.ts:25} `toError` · {projects/ProjectCard.tsx:15, home/RecentProjects.tsx:21} `when` | 복사본 · D6-1 "로그 헬퍼는 ipc 한 곳" | 중간 | 사본 주석의 기준인 "세 번째 쓰임"을 이미 넘었다(4벌). F8 편집기·F7 대화가 각각 사본을 또 만들고, E_IPC 로그 문구 형식을 바꾸면 6곳을 고친다 | `toError` → `ipc` 에 `asAppError(e, scope)` 로(ipc 의 log·toAppError 를 쓰므로 ui 가 아닌 ipc 가 맞음). `when` → `ui/format.ts`(순수 문자열) |
| L-1 | src-tauri/src/error.rs(215/350) | 전체 350 | 낮음 | F9 코드 추가 때 전체가 넘는다(코드 줄은 여유) | 테스트(L216~)를 `error_tests.rs` 로. 다음 오류 코드 발주에 같이 |
| L-2 | src-tauri/src/lib.rs:39 `run` 101줄 | 함수 50 | 낮음 | 명령·상태가 F 마다 늘어 run 이 계속 자란다(lib.rs 는 최근 변경 빈도 1위, 27회 [실측]) | setup 클로저 본문을 `fn setup(app)` 으로 뺀다. 명령 목록은 데이터라 그대로 둔다 |
| L-3 | crates/core/src/validate_design.rs:51 (76줄) | 함수 50 | 낮음→F8 때 중간 | F8 범위(T8.2)가 이 함수에 칸 검사를 더한다 | F8 범위 발주에서 요소 종류별 검사 함수로 나눈다. 인라인 테스트도 함께 분리 |
| L-4 | features/projects/CLAUDE.md "나가는 것: ipc(projects·presets·fonts·assetUrl)·canvas" · ProjectCard.tsx:25 | 안내 파일과 코드 불일치 | 낮음 | 썸네일 작업자가 이미 canvas 를 쓴다고 오해한다 | 코드는 canvas·presets·fonts 를 import 안 함(회색 자리 shortcut). 안내 파일을 사실대로 고치거나 썸네일 구현(§9 질문 3) |
| L-5 | src-tauri/src/presets/CLAUDE.md "들어오는 것: …projects(생성 때 복사)" | 안내 파일과 코드 불일치 | 낮음 | 다음 작업자가 projects→presets 의존이 허용된 줄 안다(D3 는 금지) | "projects 는 모듈이 아니라 `presets/assets` 폴더를 storage 경로로 읽음"으로 고침 |
| L-6 | src-tauri/src/projects/store.rs:24 `PRESETS_DIR` · storage/assets.rs:106 | D5 경로는 storage 한 곳 | 낮음 | 프리셋 자산 폴더를 옮기면 storage·presets·projects 3곳을 고친다 | `storage::resolve(dir, "preset", key)` 를 쓴다. 건드릴 때 |
| L-7 | features/generate/{Generate.module.css:192, ResultGallery.module.css:24} `.vh` | 복사본 | 낮음 | 화면 읽기 숨김 규칙을 바꿀 때 2곳(F8 이 live 영역을 쓰면 3곳) | `ui/global.css` 의 전역 `.vh` 1개 |
| L-8 | src-tauri/src/jobs/pick.rs:19 `Assignment.reused` | 운영 코드에서 안 읽는 칸 | 낮음 | 없음(테스트 표현용) | 그대로 두거나 `#[cfg(test)]` 헬퍼로. 우선순위 없음 |
| L-9 | 인라인 테스트로 전체 350 초과 11파일(§1 마지막 행) | D6 "길면 tests.rs" | 낮음 | 건드리는 파일만 비용 | 건드리는 발주에서 같이 분리(기존 안내 파일 규칙 그대로). 일괄 분리 발주는 하지 않는다 |

## 4. 분할 필요 목록
| 순서 | 대상 | 새 경계(무엇이 바뀔 때 수정되나) | 공개 진입점 | 시점 |
|---|---|---|---|---|
| S1 | projects/commands.rs → + `create.rs` | commands.rs = 명령 시그니처·`blocking` 종단·작은 도우미(명령 계약이 바뀔 때) / create.rs = 생성 검사·로고 키·기본 이름(생성 규칙이 바뀔 때) | 불변(`projects_create` 는 commands.rs 에 남고 create.rs 의 `pub(super) fn create` 를 부름) | 단계 5 첫 projects 발주 전 |
| S2 | jobs/commands.rs → + `lifecycle.rs` | commands.rs = 생성 요청 `accept`·생성 재료(프리셋·템플릿) / lifecycle.rs = 작업 자리·제공자 재료 읽기·이벤트 송신·끝 줄(작업 수명 규칙이 바뀔 때, F5·F7 공용) | 불변(`jobs_generate`·`jobs_cancel`) | F7 발주 전 |
| S3 | jobs 테스트 | generate_tests.rs 는 더하지 않고, 새 흐름은 `<흐름>_tests.rs`(이미 model·photo 가 그렇게 나뉨) | — | 규칙으로(jobs CLAUDE.md 한 줄) |
| S4 | error.rs 테스트 → `error_tests.rs` | 코드 표·AppError 는 오류 코드가 바뀔 때, 테스트는 따로 | 불변 | 다음 오류 코드 추가 발주와 같이 |
| S5 | validate_design 함수 | 요소 종류별 검사 함수 | 불변 | F8 범위 발주와 같이 |
| (보류) | fonts/store.rs·ai/status.rs·presets/store.rs | 인라인 테스트만 분리 | 불변 | 그 파일을 건드릴 때만 — 단계 5 예정 없음 [추정] |

- 가장 단순한 대안: 줄 수 상한을 그 파일만 예외로 올리기. 얻는 것은 발주 0건이다. 포기하는 것은 F7 이 생성·대화 두 흐름을 한 파일에 섞는 일이고, 그러면 생성 규칙만 바꾸는 발주도 대화 흐름을 읽어야 한다. → 기각 [제안]
- 새 모듈 대신 흡수하는 대안: F7 대화 수정을 별도 `edit` 백엔드 모듈로 만들지 않고 jobs 안 `edit.rs` 로 둔다. D3 의 jobs 역할이 이미 "F7 대화 수정"을 포함하므로 흡수가 맞다 [제안]

## 5. 공용화 우선순위
| 순위 | 대상 | 놓을 곳 | 이유(언제 비싸지나) | 묶을 발주 |
|---|---|---|---|---|
| 1 | `Modal`(2벌 + Settings 자체 틀) | `ui/Modal.tsx`·`Modal.module.css` | 단계 5 확인창 2개+. 이미 갈라짐 | 단계 5 첫 화면 발주 **전** 단독(파일 4~5개: ui 2·projects 1·editor 1·테스트) |
| 2 | `limit()` 9벌 | core `limits.rs` | F8·F9 가 키를 더할 때마다 런타임 패닉 지점 | F8 범위 발주 전 단독, 또는 2건(core+앱 6곳은 파일 7개라 나눔: core·assets·templates·fonts / projects·presets·jobs) |
| 3 | `toError` 4벌·`when` 2벌 | `ipc` `asAppError` · `ui/format.ts` | F7·F8 사본 증가. home 안내 파일(V-6) 선행 | Modal 다음, 기계적 치환(effort medium 가능) |
| 4 | `useLayoutDeps` 2벌(로그 문구 1줄만 다름 [실측 diff]) | `canvas` 에 못 둠(ipc 금지) → 화면 쪽 공용 자리가 없음. 안 A: `features/<x>/index.ts` 로 한 화면이 내보내고 다른 화면이 씀. 안 B: 새 `src/hooks/`(ipc+canvas 의존 층) | 세 번째 사용처(F9 출력 미리보기)가 생기면 | 단계 6(F9) 착수 때. 지금은 두 벌 유지 [제안] |
| 5 | `.vh` 2벌 | `ui/global.css` | 비용 작음 | 아무 generate 발주에 끼움 |

## 6. "N1~N5 전에 필수"
1. **N1~N5(+N1b·N1c) 완료 확인과 문서 상태 갱신**(V-1). runner 가 실행할 것: `cargo test -p popeditor --lib -- --ignored keyring`(dbus-run-session·gnome-keyring 안) · `-- --ignored dialog`(xvfb-run) · N4 막힌 `XDG_DATA_HOME` 확인 · N2 가짜 `APPDIR` 테스트 · N5 화면 테스트. 결과대로 로드맵 16행·spec F2 상태 줄을 메인이 고친다. 미완이 있으면 그 N 만 발주한다
2. 그 밖의 구조 선행 조건은 **없다**. platform 파일 나누기·의존 방향이 linux-release §3 과 맞다 [실측 §2]. 남은 N6~N8(smoke.sh·CI·release.yml)은 앱 코드 경계를 건드리지 않는다

## 7. "단계 5(F8·F7) 전에 필수" (N 다음)
1. S1 projects/commands.rs 분할(V-2)
2. S2 jobs/commands.rs 분할 + S3 테스트 규칙(V-3) — F7 직전이면 됨, F8 먼저면 미뤄도 됨
3. `ui/Modal` 공용화(V-4)
4. `features/home/CLAUDE.md`(V-6)
5. **단계 5 구조안**(architect 별도 발주) — 이번 점검 범위 밖이다. 정할 것: ① 선택·드래그를 canvas 에 넣을지(지금 canvas 는 읽기 전용 계약) editor 에 둘지 ② F7 대화 기록 `chat.json`·되돌리기 1단계의 소유(projects 저장 + 화면 중개 = D3 안 A 를 그대로 따르면 jobs→projects 의존 없음) ③ EditorScreen(212줄)의 사전 분할표 ④ `useAutosave` 늦은 응답(editor CLAUDE.md 에 적힌 F8 확인 사항)

## 8. 변경 축(V)별 "새 종류 하나 추가 시 수정 파일 수"
- V1 출력 형식: export 모듈 없음 → 셀 수 없음 [모름 — 단계 6]
- V2 입력 종류: `assets/<종류>.rs`·`assets/mod.rs`(등록)·생성 화면 허용 목록·`limits.json`(크기) = 2모듈 + 공유 데이터 [추정 — 화면 허용 목록 위치는 안 읽음]. s4 목표와 같음
- V3 제공자: `ai/<id>.rs`·`ai/mod.rs`(PROVIDERS)·`ai/model.rs`(카탈로그) + Windows 설치 폴더가 따로면 `platform/windows.rs:44` 표 = 1~2모듈. jobs·settings·화면 운영 코드에 제공자 id 문자열 없음 [실측 grep — 테스트·예시 문자열만]. 목표 충족
- V4 템플릿: `resources/templates/builtin.json` 1파일 [실측 templates CLAUDE.md·builtin.rs]
- V5 Mac: `platform/mac_cred.rs`·`mod.rs`·`Cargo.toml`·`tauri.conf.json`·워크플로(linux-release §3 그대로) — 기능 모듈 0

### 부록: features/home/CLAUDE.md 초안(메인이 옮김, 30줄 이하)
```
# app/src/features/home — 홈 화면 (F1 첫 화면 · F10 최근 프로젝트)
역할: 첫 화면 안내(새 시안 만들기·단계 바로가기)와 최근 프로젝트 3개. 홈 구성·최근 목록 규칙이 바뀔 때 수정된다
설계: docs/spec/popeditor.md 공통 "홈"·F10 · docs/design/ui.md · 모양 참고 prototype/index.html(손으로 다시 씀, import·복사 금지)

공개 진입점: `index.ts` — `HomeScreen`(shell screens 가 씀)

의존
- 나가는 것: ipc(projects.list·open, log·toAppError)·ui(Icon·messages·nav)·domain(ProjectMeta)
- 들어오는 것: shell
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, shell, prototype

| 파일 | 역할 |
|---|---|
| HomeScreen.tsx | 새 시안 만들기 → navigate("generate"), 단계 바로가기, RecentProjects 배치 |
| RecentProjects.tsx | projects.list 에서 손상 제외 최근 3개, 0개 안내. 누르면 projects.open 으로 먼저 확인 → 성공 navigate("editor", id) / 손상·없음은 홈에 머물며 E_FILE_BROKEN(이름 포함). 화면을 떠난 뒤 늦은 응답 무시. `toError`·`when` 은 projects 의 복사본(shortcut, 공용화 후보) |
| Home.module.css | 화면 스타일 |

규칙
- 문구는 `ui/messages` 카탈로그, 오류는 `formatError`. 정렬은 백엔드 순서 그대로

테스트: `npm test -- features/home` (Vitest, ipc 모의)
```
(초안 근거: HomeScreen.tsx·RecentProjects.tsx import 줄과 커밋 2edb5c0·dde0f5f 메시지 [실측]. prototype 파일 이름은 [추정])

## 9. 대안 (점검 결론 전체에 대한)
- **안 A(권장) — 단계 5 직전에 필요한 분할·공용화만**: S1·S2·Modal·home 안내 4건, 나머지는 건드릴 때. 얻는 것은 발주 수가 적고 F8·F7 첫 발주가 막히지 않는다는 점이다. 포기하는 것은 인라인 테스트 초과 11파일과 `limit()` 9벌이 한동안 남는다는 점이다
- **안 B — 지금 일괄 정리**: 인라인 테스트 11파일 분리·limit 통합·사본 전부 공용화를 한 번에. 얻는 것은 줄 수 위반이 0이 된다는 점이다. 포기하는 것은 발주 6~8건이고, 그 사이 기능 진행이 멈춘다. 사용처가 늘지 않는 파일(fonts/store·ai/status·smoke)까지 비용을 낸다
- **안 C — limits 만 앱 크레이트 `limits.rs`**(core 대신): core 의 3벌은 그대로 남는다. core 는 앱 크레이트를 볼 수 없어 단일화가 반쪽이 된다 → core 쪽이 낫다

## 10. 손대지 않아도 되는 것
- 백엔드 모듈 경계·D3 표·`jobs → settings` 절, projects 의 "화면이 중개" 구조(안 A) — 위반 0건
- 화면 의존 방향·eslint 규칙·canvas 의 ipc 금지 계약
- platform 파일 배치(linux.rs·linux_cred.rs·other.rs·windows*.rs) — linux-release §3 그대로
- ai 모듈(V3 목표 충족), templates(V4 = 데이터 1파일), assets Importer
- settings/commands.rs(292줄 — 여유), fonts/store.rs·ai/status.rs·presets/store.rs(코드 줄은 상한 안, 단계 5 예정 없음)
- projects 가 `presets/assets` 의 로고를 복사하는 데이터 흐름 자체(문서화된 설계, 경로 상수만 L-6)
- `useLayoutDeps` 두 벌(세 번째 사용처 전까지), SettingsDialog 의 자체 모달 틀

## 11. 메인이 정할 것(권장 먼저)
1. **N1~N5 상태 처리**: (권장) runner 로 완료 기준 실행 → 통과분 로드맵·F2 상태 `완료` / 코드 커밋만 보고 바로 `완료` 표시 / N 을 처음부터 다시 검토(reviewer·security-reviewer)
2. **단계 5 전 정리 범위**: (권장) 안 A 4건 / 안 B 일괄 / 정리 없이 F8 착수(첫 발주에서 분할 필요가 오면 그때)
3. **F10 썸네일**(spec F10 출력에 "썸네일", 지금은 회색 자리인데 F10 `완료`): (권장) 단계 5 에서 카드가 `projects_open` 결과로 DesignView 그림(s4 §6 원안, 백엔드 무수정) / 목록 응답에 시안 포함(projects_list 계약 변경) / 단계 6 PNG 썸네일 캐시까지 회색 유지(F10 상태 줄에 예외 기록)
4. **limits 통합 위치**: (권장) core `limits.rs` / 앱 크레이트 `limits.rs`(core 3벌 남음) / 지금처럼 모듈마다

## 12. 확인 못 한 것
- N1~N5 완료 기준 테스트(키링·Xvfb·막힌 폴더)를 실행하지 않았다. 커밋과 코드 존재만 봤다 [모름]
- 게이트가 안내 파일 없는 `features/home` 수정을 실제로 거부하는지 [모름]
- 컴포넌트 80줄 판정은 근사 스크립트라 화살표 컴포넌트는 덜 잡혔을 수 있다 [추정]
- 읽지 않은 것: features/generate 허용 목록 위치(V2 셈), ipc·domain·presets 화면·settings 화면 안내 파일 본문, core·render CLAUDE.md 본문, export 관련(아직 없음)
- `folder-check.py` 결과는 발주에 첨부되지 않아 쓰지 않았다. 변경 빈도는 `git log -n 300` 으로 대신했다

## 13. 결정 (2026-12-09 사용자 확정)
1. N1~N5: runner 로 완료 기준 실행 → 통과분만 로드맵·F2 상태 `완료`, 미완은 그 N 만 발주
2. 단계 5 전 정리: 안 B 일괄 — S1·S2·S3·S4 · ui/Modal · limits(core `limits.rs`) · toError→ipc·when→ui · `.vh`→ui/global.css · home 안내 파일(메인). useLayoutDeps 는 §5 대로 단계 6, S5 는 F8 발주와 같이
3. F10 썸네일: 단계 5 에서 카드가 projects_open 결과를 DesignView 로 그림(백엔드 무수정). 그때까지 F10 상태 줄에 예외
4. limits 통합 위치: core `limits.rs`(앱·core 모두 사용, 시작 때 키 검사)

