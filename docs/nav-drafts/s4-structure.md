# 단계 4 (F4·F5·F6·F10) — 구조안·발주 분할표 (초안, architect 2026-12-05)

> 근거: spec F2·F4·F5·F6·F10(F8·F9·F11 경계만), design/{baseline,design-format,render,ai-cli}.md, structure.md, nav-drafts/f2-ai-structure.md, 모듈 CLAUDE.md 10개, 현 코드(시그니처 grep·부분 Read)
> 표시: [실측] 파일·명령 근거 · [추정] · [제안] · [모름]

## 0. 지금 코드에서 확인한 것
- core: `Design`·`Element`·`Preset`·`migrate::read`·`asset_key` 만 있다. `template.rs`·`project.rs`·`ai_wire.rs`·`refit` 파일이 **없다** [실측 ls·lib.rs]. 그런데 core `CLAUDE.md` 파일 표·공개 진입점은 이것들이 있다고 적는다 → 안내 파일과 코드 불일치(메인 갱신 대상)
- core 검증은 프리셋만 있다(`validate_preset`). 시안 범위 검사(F8 범위)·안전 여백 판정은 Rust·TS 모두 없다 [실측 grep]. `limits.json` 에 요소·프롬프트·첨부 칸이 없다 [실측]
- ai: `Provider` 는 상태용 순수 메서드 3개뿐이다. 실행 인자·응답 분류는 주석 자리만 있다(provider.rs L65-66) [실측]
- ai `exec::ExecSpec.args` 는 `&'static [&'static str]` 이다. 주석이 "F6 에서 동적 인자가 필요해지면 타입을 다시 정한다"고 적는다. **취소 수단이 없다**(마감까지 폴링만) [실측 exec.rs L27-44·L171-194]
- ai 작업 폴더는 `status.rs` 안 `temp_dir()/popeditor-ai-<난수>` 다 [실측 L214-223]. 실행에도 같은 것이 필요하다
- `overview::compute(rows, order, auth, has_key)` 가 "사용 가능" 판정과 기본 제공자를 계산한다 [실측]. 다른 제공자 재시도 대상은 이 판정을 재사용하면 된다. 단 `usable` 이 함수 안 클로저라 밖에서 못 쓴다
- 우선순위·인증 방식은 `settings::SettingsStore::get() -> Prefs` 에 있다 [실측]. D3 는 jobs → settings 를 허용하지 않는다
- 오류 문구: `E_NO_PROVIDER`·`E_CLI_MISSING`·`E_LOGIN`·`E_LIMIT`·`E_BAD_RESPONSE`·`E_TIMEOUT`·`E_KEY`·`E_CLI`·`E_CANCELLED` 가 `messages.ko.json` 에 있다. `ErrorCode` enum 에는 없다 [실측 error.rs]
- storage: `put_asset(dir, bytes, ext) -> AssetKey`·`resolve(area)` 가 있다. `tmp` 영역은 `tmp/assets/` 로 임시 배치("F5 착수 때 F3 에 확정" 주석) [실측 assets.rs L107]. 자산 복사·tmp 비우기 함수는 없다 [실측]
- render: `svg_clean`·`layout`·`font_info` 가 있다. `scene`·`raster`·`pdf` 없음 [실측]. `fonts_layout` 명령은 아직 없다 [실측 grep]
- presets: `presets::load(store, id)` 가 "projects·jobs 용"으로 이미 공개됐다 [실측]
- 화면: features 에 `presets`·`settings` 만 있다. generate·projects·editor 는 shell 등록표에서 `Placeholder` 다 [실측 screens.ts]. 화면 컴포넌트 props 는 `{title}` 뿐이라 "프로젝트 ID 를 들고 편집 화면으로" 전환이 없다 [실측]
- `canvas/` 폴더 없음. FontFace 등록은 presets 의 `FontList.tsx` 안(`popfont ` 접두)에만 있다 [실측]
- 줄 수 꽉 찬 파일: `presets/mod.rs` 350 · `fonts/mod.rs` 309 · `ai/exec.rs` 440(테스트 L238~) · `ai/status.rs` 452(테스트 L238~) · `storage/assets.rs` 427(테스트 L202~) · `core/validate.rs` 473 [실측 wc]

## 1. 결정 — 모듈 경계 (안 A, 권장)
structure.md 의 templates·assets·jobs·projects·canvas 를 그대로 쓴다. 바꾸는 것은 셋이다 [제안].
1. **jobs → settings 읽기 의존 추가**(D3 절 추가). jobs 가 "자동" 제공자·재시도 대상을 계산하려면 우선순위·인증 방식이 필요하다. 쓰는 것은 `SettingsStore::get()` 하나다
2. **projects 는 presets·jobs·assets 를 모른다**(D3 그대로). 프리셋 복사본·시안·첨부 메타는 화면이 jobs 결과에서 받아 `projects_create` 로 넘긴다. 최신 프리셋은 화면이 `presets.get` 으로 받아 `projects_reapply` 로 넘긴다. 백엔드는 core 로 다시 검증한다
3. **jobs → fonts 의존은 만들지 않는다**(render.md 결과 L79 의 열린 결정). 시안 폰트는 AI 답을 쓰지 않고 브랜드 킷 role 규칙(title→제목 폰트, 나머지→본문 폰트)으로 앱이 정한다. 그래서 `from_ai` 에 폰트 목록이 필요 없다. 대체 폰트 배지는 화면이 레이아웃 결과(`fallback`)로 단다. F7 에서 AI 폰트 변경이 필요해지면 그때 다시 정한다

의존(백엔드): `boot → (jobs, projects, templates, assets, fonts) ` · `jobs → (ai, settings, presets, templates, assets, core)` · `projects → (storage, core)` · `templates → (storage, core)` · `assets → (storage, core, render)`
의존(화면): `shell → features → (ipc, ui, canvas, domain)` · `canvas → domain`(ipc 금지, 자산 URL·레이아웃 조회는 함수 인자로 받음)

### 1-1. 백엔드 파일 (무엇이 바뀔 때 수정되나)
| 파일 | 역할 | 수정되는 때 |
|---|---|---|
| core `template.rs` | Template 타입·Format·`from_design`(텍스트 → 자리표시, 이미지 src null)·`fit_to(w,h)`(축별 비율, 글자 크기는 작은 비율) | 템플릿 형식 **(되돌리기 어려움)** |
| core `project.rs` | ProjectMeta 타입·Format | 프로젝트 형식 **(되돌리기 어려움)** |
| core `validate_design.rs` | 시안 범위(limits)·ID 유일·자산 키 형식·canvas==preset | F8 범위·불변식 |
| core `warnings.rs` | 필수 문구 누락·안전 여백 침범(회전 상자). 공유 fixture `app/shared/fixtures/safe-area/` | 경고 배지 규칙 |
| core `refit.rs` | 균일 맞춤(작은 비율·가운데·글자 크기 비례) | F10 재적용 규칙 |
| core `ai_wire.rs` | 와이어 타입(평평한 요소: kind·role·x..·text·attachment·logo)·`extract_json`(코드펜스·잡음 허용, 1MiB 상한)·`parse_wire` | AI 응답 모양 |
| core `from_ai.rs` | 와이어 → Design: clamp·기본색·첨부 번호 → 자산 키·ID(난수 인자)·0요소 시안 실패 | 정규화 정책 |
| core `brand.rs` | role 별 브랜드 폰트·로고 고정 위치에 첫 로고 배치(안전 여백 안, 폭 = 짧은 변 25%·높이 = 폭의 0.35배, 2026-12-09 사용자 확정) | 브랜드 킷 반영 규칙 |
| core `conform.rs` | 템플릿 구성 검사: 텍스트 role·로고 슬롯이 템플릿과 같아야 함, 남는 요소 버림, 첨부 없는 이미지 슬롯 삭제 / 같은 템플릿 두 안의 "배치 다름 5%" 판정 | F4·F5 구성·다양성 규칙 |
| `app/shared/ai/generate.schema.json` | 와이어 JSON Schema(손으로 씀, claude `--json-schema`·codex `--output-schema` 공용) | AI 응답 모양 |
| ai `provider.rs` | + `RunRequest`·`RunErrorKind`(8원인 중 CLI 쪽 6개)·트레이트 `run_args`·`extract_payload`·`classify` | 실행 계약 |
| ai `claude.rs`·`codex.rs`·`agy.rs` | + 실행 인자·봉투 해제(claude `structured_output`/`result`, codex 마지막 메시지, agy JSON)·문구 분류 | 그 CLI 옵션·문구 |
| ai `workdir.rs` | status.rs 의 작업 폴더를 옮김(난수 이름·create_dir·Drop 삭제) | 작업 폴더 규칙 |
| ai `exec.rs` | args `Vec<OsString>`(앱이 만든 값만)·`cancel: Option<Arc<AtomicBool>>`→ kill_tree·`Cancelled` | 실행 방식 |
| ai `exec_tests.rs` | exec 테스트 분리(줄 수) + 취소 테스트 | — |
| ai `run.rs` | discover → workdir → 인증별 env → exec(180초) → classify. 결과 `Result<String /*payload*/, RunError>`. F7 도 재사용 | 실행 흐름 |
| ai `fake_cli.rs`(test) | 시나리오 스크립트 생성기(§3) | 테스트 장치 |
| `assets/mod.rs` | 명령 `assets_import`(raw 본문)·`assets_clear_tmp`, `Importer` 트레이트(D4, V2), tmp 메타 메모리 맵 | 입력 종류 추가(V2) |
| `assets/image.rs` · `assets/pdf.rs` | PNG/JPG(헤더 크기)·SVG(svg_clean) / PDF·PDF 호환 .ai(헤더 `%PDF-`, 첫 페이지 → PNG 는 §8 결정 뒤) | 그 형식 |
| `storage/tmp.rs` | tmp 경로·비우기(시작·종료·화면 이탈)·`copy_asset(from, to, key)` | 폴더 배치 |
| `storage/id.rs` | presets/id.rs 를 옮김(templates·projects 공용, 가로 의존 대신) | ID 규칙 |
| `templates/mod.rs`·`store.rs`·`builtin.rs` | 명령 `templates_list`·`templates_save`·`templates_delete` / `templates/<id>.json` / `include_str!` 내장 10종 | 템플릿 흐름 |
| `resources/templates/builtin.json` | 기본 10종 데이터(배열 1파일) | V4 = 이 파일만 |
| `jobs/select.rs` | 제공자 결정(자동/지정·E_NO_PROVIDER)·다른 제공자 대상·API 키 재시도 표시 조건(순수) | F6 버튼 규칙 |
| `jobs/pick.rs` | 자동 템플릿 배정(프리셋 방향, 정사각은 전부, 서로 다른 템플릿, 난수 인자) | 다양성 규칙 |
| `jobs/prompt.rs` | stdin 문서 조립(규칙·스키마 예시(agy)·브랜드 킷·템플릿 뼈대 JSON·첨부 목록·이미지 텍스트 대체·사용자 프롬프트) | 프롬프트 문구 |
| `jobs/generate.rs` | 흐름: 선택 → 배정 → 프롬프트 → `Run` → 추출·정규화·브랜드·구성·경고 → 형식 오류 1회 재요청 → 일부 성공 | 생성 흐름 |
| `jobs/mod.rs`·`events.rs` | 명령 `jobs_generate`(작업 ID 반환, Channel)·`jobs_cancel`, `JobStore`(동시 1개) / 이벤트 enum | 명령·이벤트 계약 |
| `projects/mod.rs`·`store.rs`·`commands.rs` | 명령 `projects_list/open/create/save_design/rename/delete/reapply` / 폴더 읽기·쓰기·손상 격리 / 명령 경계 | 프로젝트 흐름 |
| `fonts/layout.rs` | 명령 `fonts_layout(texts[])`(개수·길이 상한) | 레이아웃 명령 |
| `error.rs` | + 코드 9개(params `provider`·`detail`) | 오류 코드 |

### 1-2. 화면 파일
| 파일 | 역할 | 수정되는 때 |
|---|---|---|
| `canvas/DesignView.tsx`·`svg.ts` | Design + layouts → SVG(render.md R1). 요소 → 속성 변환은 순수 함수 | 그리기 규칙 |
| `canvas/layoutMemo.ts`·`fontFaces.ts` | `useLayouts(design, fetch)` LRU 500(R5) / 런 패밀리 FontFace 등록(`urlOf` 인자) | 캐시·폰트 로드 |
| `ui/nav.ts` | `ScreenProps {title, projectId?, navigate(to, projectId?)}` 타입 | 화면 전환 계약 |
| `ipc/jobs.ts`·`templates.ts`·`projects.ts` | 묶음 + DTO. jobs 는 Channel 구독 해제 함수 반환 | 명령 계약 |
| `ipc/assets.ts` | 기존 URL 헬퍼 + 묶음 `assets.import·clearTmp`(파일 이름 충돌 — 같은 파일에 둠) | — |
| `features/generate/` | `GenerateScreen`·`GenerateForm`·`Attachments`·`TemplateGallery`·`useGenerateJob`(상태 기계)·`ProgressPanel`·`FailPanel`·`ResultGallery`·`VariantCard`·`generateDraft.ts` | F4·F5·F6 화면 |
| `features/projects/` | `ProjectsScreen`·`ProjectCard`(썸네일 = DesignView)·`RenameDialog`·`DeleteDialog` | F10 목록 |
| `features/editor/` | (단계 4 자리) `EditorScreen`(읽기 전용 DesignView·재적용·내 템플릿 저장)·`SaveTemplateDialog`·`useAutosave`·`SaveStatus` | 단계 5 에서 F8 로 커짐 |
| `shell/AppFrame`·`screens.ts`·`StatusBar` | projectId 전달·등록표 3줄·상태줄 저장 상태(editor index 의 `SaveStatus`) | 화면 추가 |

- 줄 수 선분할: generate 는 처음부터 위 10파일로 나눈다(목업이 폼·갤러리·진행·실패·결과 5영역). core 정규화는 ai_wire/from_ai/brand/conform 4파일. exec·status 테스트는 별 파일로 뺀다 [제안]

### 1-3. 변경 축별 수정 파일 수 (목표)
- V3 제공자 추가: `ai/<id>.rs`(상태+실행+분류)·`ai/mod.rs` 표 1줄·messages 안내 = 2모듈. jobs·화면 무수정
- V4 기본 템플릿 추가: `builtin.json` 1파일 / V2 첨부 종류 추가: `assets/<종류>.rs` + 생성 화면 허용 목록 = 2모듈

## 2. 대안
- **안 B — 결과를 백엔드가 보관**: `JobStore` 가 마지막 결과(프리셋 스냅샷·시안·첨부)를 들고, `jobs_pick(jobId, index)` 가 `projects::create` 를 부른다. 얻는 것: 시안·프리셋이 화면을 왕복하지 않는다, 검증 1회. 포기하는 것: jobs → projects 가로 의존과 결과 수명(언제 버리나) 관리가 생긴다. 재적용도 projects → presets 가 필요해진다. 결과 크기(시안 4개 < 1MB)로는 왕복 비용이 작아 A 가 단순하다
- **안 C — N안을 N번 병렬 호출**: 얻는 것: 한 안 실패가 다른 안과 독립(T5.5 자연스러움), 안마다 진행 표시. 포기하는 것: 한도 소모·비용 N배, 무료 계정 한도(E_LIMIT) 빨리 닿음, 동시 프로세스 N개의 취소·정리. claude 3안 한 번에 11.3s [실측 ai-cli.md] 라 A(한 번 호출)로 Q1 충족
- **안 D — jobs → settings 대신 boot 주입**: boot 가 `Arc<dyn Fn() -> Prefs>` 를 JobStore 에 넣는다. D3 표를 안 바꾸지만 간접층 1개. 읽기 1함수라 직접 의존(A)이 단순하다
- 결론: A. 메인 승인 필요 — D3 절 추가 1건(jobs → settings), structure.md 의 canvas·storage(tmp·id) 줄 갱신

## 3. AI 실행 계약
- **입력**: 프롬프트·브랜드 킷·템플릿 뼈대·첨부 설명 전부 stdin(UTF-8, 256KiB 상한). argv 는 앱이 만든 값만: 고정 옵션·작업 폴더 경로·스키마 파일 경로·첨부 복사본 경로(`a1.png` 처럼 앱이 붙인 이름). 사용자 문자열은 argv 에 넣지 않는다(테스트: argv 에 프롬프트 표식 없음)
- 첨부는 작업 폴더에 `a<n>.<ext>` 로 복사한다. 원래 파일 이름은 stdin 문서에만
- **형식 강제** [실측 ai-cli.md, 세부 옵션은 추정]
  - claude: `-p --output-format json --json-schema <스키마 문자열> [--add-dir <작업 폴더>]` → 봉투 `structured_output`, 없으면 `result` 에서 `extract_json`
  - codex: `exec --json --output-schema <작업 폴더/schema.json> [-i <a1.png>]…` → JSONL 마지막 에이전트 메시지 [추정]. git 저장소 밖 실행 옵션 필요 여부 [모름 — 단계 7]
  - agy: `-p --output-format json` + 프롬프트 안 스키마 예시·규칙 → 코드펜스 제거 [추정]. 이미지 미지원 표 그대로(텍스트 대체)
  - 권한 우회 플래그는 쓰지 않는다. claude 도구 제한 옵션(쓰기·셸 금지)을 붙일 수 있는지 [모름 — H8 에서 runner 확인]
  - 위험: Windows npm `claude.cmd` 는 cmd.exe 를 거쳐 명령줄 8191자·따옴표 해석 문제가 생길 수 있다 [추정]. 스키마를 2KB 안으로 줄이고, 단계 7 Windows 에서 확인. 막히면 파일 경로를 받는지 확인하거나 claude 도 프롬프트 규칙 방식으로 내린다
- **N안**: 한 번 호출로 `{"designs":[…N…]}` 를 받는다. 안마다 앱이 배정한 템플릿 ID 를 지시한다
- **정규화 순서**(core 순수): extract → parse → `from_ai` → `brand` → `conform` → `validate_design` → `warnings`. 안 하나가 실패하면 그 안만 버린다. 남은 수 M < N 이면 일부 성공. **M = 0 이거나 extract/parse 실패면 형식 오류**
- **형식 오류 1회 재요청**: jobs 가 같은 제공자·같은 입력으로 1번 더 부른다(D3 jobs 역할 "재시도"). baseline D4 의 "Provider::run 안" 을 이 위치로 확정한다 [제안]. 두 번째도 실패면 E_BAD_RESPONSE
- **타임아웃**: 시도마다 180초 [제안 — 명세 "응답이 180초"]. 넘으면 kill_tree → E_TIMEOUT(재요청 안 함)
- **취소**: `jobs_cancel(jobId)` → AtomicBool → exec 폴링(10ms)이 kill_tree → `Cancelled`. 재요청 사이에도 플래그를 본다. 1초 안 [Linux 실측은 H7]
- **8원인 분류**(판정 순서 고정, 종료 코드 + 문구)

| 순서 | 조건 | 코드 |
|---|---|---|
| 1 | 취소 플래그 | E_CANCELLED |
| 2 | 마감 초과 | E_TIMEOUT |
| 3 | 실행 파일 없음(discover·spawn NotFound) | E_CLI_MISSING |
| 4 | 종료 0 + 봉투 정상 → payload | (정규화로) |
| 5 | 한도 문구: codex `hit your usage limit`(U+2019·ASCII 둘 다) · agy `exhausted your quota` · claude `rate_limit`·`usage limit`·`credit balance is too low` [실측 문구 ai-cli.md, claude 실제 문자열은 추정] | E_LIMIT |
| 6 | 인증 문구: claude `Not logged in`·`authentication`·`invalid api key` / codex `401`·`Not logged in` / agy·gemini 종료 41·`Auth method` [일부 추정] → 인증 방식 API 키면 E_KEY, 계정 로그인이면 E_LOGIN | E_KEY / E_LOGIN |
| 7 | 그 밖 0 아닌 종료·봉투 `is_error` | E_CLI(`detail` = stderr 첫 줄, 비면 stdout 첫 줄, redact 후 200자, 비면 `알 수 없는 오류`) |
| 8 | 종료 0 이지만 payload·정규화 실패 | 형식 오류 → 재요청 → E_BAD_RESPONSE |
- **진행 이벤트**(Tauri Channel, 작업마다 1개, D1)
```ts
type JobEvent =
 | {type:"started"; jobId:string; provider:{id:string; name:string}; stepped:boolean}
 | {type:"phase"; phase:"template"|"layout"|"copy"|"render"}   // stepped 일 때만
 | {type:"retrying"; reason:"badResponse"}
 | {type:"done"; requested:number; preset:Preset; designs:{design:Design; templateId:string; templateName:string; warnings:("requiredMissing"|"safeMargin")[]; imageAsText:boolean}[]}
 | {type:"failed"; error:AppError; retryOther:{id:string; name:string}|null; retryKey:boolean}
 | {type:"cancelled"}
```
  - 경과 초는 화면이 `started` 시각부터 센다(백엔드 심장박동 없음). 막대는 경과/60초, 95% 상한 [제안]
- **요청**: `jobs_generate({presetId, prompt, attachments:[key], templateId|null, count, provider:"auto"|id, authOverride?:"apiKey"}, onEvent)`. 검사: 프롬프트 1~2000·첨부 ≤10·tmp 에 있는 키·count 1~4 → E_REQUIRED·E_RANGE·E_TOO_MANY
- **재시도 대상**(`jobs/select.rs`, ai `usable` 을 `pub(crate)` 로 꺼내 재사용): 다른 제공자 = 현재를 뺀 우선순위상 첫 사용 가능. API 키 재시도 = 원인 E_LOGIN·E_LIMIT ∧ 현재 인증 계정 로그인 ∧ 키 저장됨. `authOverride` 는 백엔드가 키 존재를 다시 확인하고 그 요청만 키 env 로 실행(설정 불변). 상태는 캐시를 쓴다(자동 재확인 없음, 캐시 예외 ①)
- **키**: API 키 방식(또는 override)일 때만 `env_set`, 계정 로그인이면 알려진 키 env 전부 제거(exec 기존 규칙) [실측 exec.rs]
- **측정**: 시도마다 `[j=<작업ID>] jobs: provider=<id> attempt=<1|2> exit=<n> class=<코드> ms=<n> designs=<M>/<N>`, 형식 오류는 design-format F5 의 `ai_wire:` 줄. 응답 원문은 Debug + redact

## 4. 가짜 CLI 테스트 장치
- 두 층으로 나눈다 [제안]
  1. **jobs 흐름 = `Run` 트레이트 대역**(jobs 안, 두 번째 구현체가 테스트 대역이라 도입 조건 충족 — F2 문서 §4-3 예고). 응답 문자열·오류 종류·지연·호출 횟수를 표로 준다 → 1~4안·일부 성공·형식 오류 후 성공/실패·취소 플래그·재시도 대상
  2. **ai 실행 = 가짜 CLI 스크립트**(`platform::write_fake_cli` 재사용, `ai/fake_cli.rs` 가 본문 생성)
     - `ok(json)`: stdin 을 버리고 정해진 봉투 출력, 종료 0
     - `fail(code, stderr)`: 8원인 문구 고정본(ai-cli.md)
     - `flaky(counter_file, first, then)`: 첫 호출 잡음·두 번째 정상(형식 오류 재요청)
     - `slow(secs)`: sleep → 마감 1초로 줄여 E_TIMEOUT
     - `tree(pid_file)`: 손자 `sleep 600 &` 를 띄우고 pid 기록 → 취소 뒤 자식·손자 `alive` = false(T6.2 Linux)
     - 모든 스크립트가 `"$@"` 와 키 env **유무**만 파일에 적는다(argv 무키·무프롬프트 검사)
  - Windows `.cmd` 판·taskkill·"남은 프로세스 0(Windows 러너)"은 단계 7 [F2 와 같음]
- 결정적 입력: 난수(ID·템플릿 배정)는 인자, 시각은 명령 경계에서

## 5. 템플릿
- 기본 10종: `app/src-tauri/resources/templates/builtin.json`(Template 배열, `include_str!`). ID `builtin-<sale|new|event|floor|brand>-<portrait|landscape>`, 기준 캔버스 1080×1920 / 1920×1080. 테스트: 10개·방향 쌍·전부 `validate_design` 통과·자산 0개
- 내 템플릿: `templates/<16hex>.json` = `{v,id,name,design}`(design-format F3). 저장 = `from_design`(텍스트 → role 별 자리표시 문구, 이미지 src null, 도형 유지). 이름 1~40·중복(내 템플릿 + 기본 이름, trim·대소문자 무시) → E_REQUIRED·E_DUP_NAME, 실패 E_SAVE. 기본 삭제 → E_READONLY
- 적용: `fit_to(preset.w, preset.h)` 로 축별 비율 변환 → 뼈대 JSON 으로 프롬프트에 → AI 결과는 `conform` 으로 구성 확인
- **자동 배정**: 후보 = 프리셋 방향의 템플릿(기본+내 템플릿, 정사각은 전부). 방향마다 기본 5종이라 N ≤ 4 는 항상 서로 다른 템플릿을 배정할 수 있다 → "템플릿 또는 배치가 다르다"가 구성으로 성립한다. 5% 판정(`conform`)은 직접 선택 모드 검사·테스트용으로만 쓴다 [제안]
- **직접 선택**: N안 모두 같은 템플릿, AI 에게 안마다 배치·문구를 다르게 하라고 지시
- 갤러리 썸네일 = 템플릿 design 을 DesignView 로(자리표시 문구 그대로). "방향 다름" = 템플릿 기준 방향 ≠ 프리셋 방향
- **기본 10종 승인**: H13 이 초안 데이터를 넣고, 갤러리(H26)가 끝나면 사용자가 앱(`npm run tauri dev`)에서 본다. 고칠 점은 `builtin.json` 만 고치는 발주(H32)로 반복한다. 승인 날짜를 spec F4 에 적는다 [제안, 질문 2]

## 6. 프로젝트
- 배치(design-format F3 그대로): `projects/<id>/{project.json, design.json, assets/}`. chat.json·undo.json 은 단계 5
- **생성**(`projects_create({preset, design, attachments:[{key,name,mime,w,h}], templateId, provider, prompt})`)
  1. core 검증: preset·design·canvas==preset·이미지 src 가 attachments 키 또는 로고 키
  2. `projects/.new-<id>/` 에 자산 복사(tmp → assets, `storage::copy_asset`) → design.json → project.json
  3. 폴더 rename `.new-<id>` → `<id>`(디렉터리 원자적 교체). 목록은 `.` 으로 시작하는 폴더를 무시, 시작 때 지움 [제안]
  - 이름 기본값 = 프롬프트 앞 20자(trim, 금지·제어 문자는 `_`, 비면 "새 프로젝트") [제안 — 메인 결정 후보]
  - 로고: jobs 가 생성 때 프리셋 로고를 tmp 에 복사해 두므로(같은 키) 생성은 tmp 한 곳에서만 복사한다
- **목록**: 폴더마다 project.json 만 읽는다(이름·프리셋 이름·수정 시각). 읽기 실패·`v` 가 더 큼·id 불일치 → `{status:"broken"}`(열기 비활성, 삭제만). 썸네일은 카드가 `projects_open` 으로 design 을 받아 DesignView 로 그린다. 도입 조건: 프로젝트 50개 초과에서 목록이 느리면 PNG 썸네일 캐시(단계 6 raster)
- **자동 저장**: `projects_save_design(id, design)` = 검증 → design.json 원자적 쓰기 → project.json `updatedAt`. 묶기·재시도는 화면 `useAutosave`: 마지막 변경 300ms 뒤 저장, 계속 바뀌어도 1초 안에 시작(maxWait), 실패하면 E_SAVE 를 상태줄에 두고 최신 값으로 30초마다 재시도. 편집 내용은 화면 state 에 남는다 [제안]
- **재적용**: 화면이 `presets.get(presetSourceId)` 로 최신 프리셋을 받는다. null 이면 버튼 비활성. 확인창 뒤 `projects_reapply(id, preset)` → core `refit` → design.json 먼저, project.json 나중. 열 때 canvas ≠ preset 이면 WARN 후 `refit` 으로 맞춰 다시 쓴다(두 파일 사이 중단 복구) [제안]
- **임시분**: tmp 는 앱 시작·종료(`RunEvent::Exit`)·generate 화면 이탈(언마운트 → 진행 작업 취소 → `assets_clear_tmp`) 때 비운다. 카드 선택은 복사라서 이탈 정리와 겹치지 않는다
- 이름 변경 1~60 + `validate_file_safe_name` → E_REQUIRED·E_FILENAME. 삭제 = 그 폴더만. T3.6 = 프리셋 수정 뒤 project.json 의 복사본 불변

## 7. 화면
- **generate**: 폼(프리셋 선택·프롬프트·첨부·시안 수·제공자·템플릿 갤러리) → 진행(제공자·경과 초·막대·단계) → 실패(메시지·버튼 3개) / 결과(카드 N + `<N>개 중 <M>개`). 상태 기계 `useGenerateJob`: idle → running → done|failed|idle(취소). 입력·첨부는 실패·취소 뒤에도 그대로
  - 제공자 드롭다운 = `settings.get()` 의 사용 가능 행 + "자동". 없으면 E_NO_PROVIDER + 설정 열기(settings index 의 SettingsDialog)
  - 프롬프트 빈칸 → 생성 비활성 + E_REQUIRED. 첨부는 화면에서 형식·크기·개수 즉시 거부, 백엔드가 다시 검사. E_FILE_BROKEN 이면 "그 파일을 빼고 진행할까요" 확인
  - 카드: DesignView(읽기 전용)·템플릿 이름·제공자·배지(필수 문구 누락·안전 여백 = 백엔드 warnings, 대체 폰트 = 레이아웃 fallback)·"이미지는 설명으로 전달됨". 선택 → `projects.create` → `navigate("editor", id)`
- **projects**: 목록(이름·프리셋·수정 시각·썸네일·열 수 없음)·열기·이름 변경·삭제 확인(`프로젝트를 삭제합니다. 내보낸 파일은 지우지 않습니다`)·새 프로젝트(→ generate)
- **canvas 범위**: 읽기 전용 DesignView 만(카드·썸네일·편집 자리). 선택 테두리·드래그는 단계 5
- **editor 자리**(단계 4): 열린 프로젝트를 읽기 전용으로 보여 주고 `최신 프리셋 다시 적용`·`내 템플릿 저장`만 둔다. 직접 편집·대화는 단계 5. 이렇게 하면 F4 완료 기준("저장한 내 템플릿으로 생성")이 편집기 없이 닫힌다 [제안, 질문 3]
- 화면 전환: `ui/nav.ts` 의 ScreenProps 로 shell 이 `projectId`·`navigate` 를 넘긴다(features 는 shell 을 import 못 함). 라우터는 여전히 없음
- 단계 표시: 질문 1 의 답에 따라 `stepped` 를 정한다. 권장안이면 세 제공자 모두 `stepped:false`(경과 초 + 막대)
- CSP: D6 도입 조건(F5 착수)대로 `default-src 'self'` + `img-src`·`font-src` 에 popasset. Linux 스모크로 빈 화면 회귀 확인

## 8. 외부 결정이 남은 것
- **PDF/.ai 첫 페이지 → PNG**(render.md R6 [모름]): pdfium(바이너리 동봉, 설치 파일 증가) / 순수 Rust 렌더러(성숙도 [모름]) / 이번엔 참고만. H12 스파이크로 후보를 재고 질문 4 로 묻는다
- **F5 60초 측정**(완료 기준): `jobs` 에 `#[ignore]` 통합 테스트 `real_cli_bench`(환경변수 `POPEDITOR_REAL_CLI=claude` 일 때만). spec 예시 입력(1080×1920, "봄 시즌 세일 30% 세로형, 꽃 배경", 상품 PNG 1장, 자동, 3안)으로 Tauri 없이 `generate` 흐름을 5회 → 중앙값·각 회 시간·성공 안 수를 출력. 이 Linux 머신(claude 로그인 [실측 C10])에서 runner 가 실행, 결과를 ai-cli.md 에 기록. Windows 재측정은 단계 7. 실제 계정 한도를 쓴다(질문 6)

## 9. 발주 분할표 (1건 = 완료 기준 1개, 수정 파일 ≤5, 테스트 파일 포함)
∥ = 앞 건과 병렬 가능. 선행(메인): D3 절 추가(jobs → settings)·structure.md 갱신·새 모듈 안내 초안(templates·assets·jobs·projects·canvas — architect 별도 발주)·core CLAUDE.md 불일치 정리·limits.json 칸 이름 확정

| 순서 | 발주 | 파일 | 완료 기준 | 테스트 |
|---|---|---|---|---|
| H1 | core 템플릿·프로젝트 타입 | core template.rs·project.rs·lib.rs(ts_gen)·fixtures template/v1·project/v1 | 두 형식 fixture 왕복·v 검사·TS 생성물 최신 | T4.2·T10.1 기반 |
| H2 ∥ | core 시안 검증·경고 | core validate_design.rs·warnings.rs·lib.rs·shared/limits.json·fixtures safe-area | 범위·ID 유일·canvas==preset·필수 문구 누락·안전 여백 표 통과 | T5.6 |
| H3 ∥ | core 균일 맞춤 | core refit.rs·lib.rs | 비율 바뀌는 재적용이 작은 비율·가운데·글자 크기 비례 | T10.6 |
| H4 | core 와이어·정규화 | core ai_wire.rs·from_ai.rs·lib.rs·shared/ai/generate.schema.json·fixtures ai-wire | 코드펜스·잡음 추출, 형식 오류 단계 분류, clamp·기본색·첨부 범위 밖 버림, 0요소 안 실패 | T6.3 기반 |
| H5 | core 브랜드·구성 | core brand.rs·conform.rs·template.rs(from_design·fit_to)·lib.rs | role 폰트·로고 고정 위치·템플릿 구성 일치·5% 판정 표 | T5.9·T4.2·T5.8 |
| H6 ∥ | ai 실행 확장 | ai exec.rs·exec_tests.rs·workdir.rs·status.rs·mod.rs | 취소 플래그 → 1초 안 자식+손자 종료, 동적 인자 argv 에 프롬프트 표식 없음 | T6.2(Linux) |
| H7 ∥ | ai 실행 계약(순수) | ai provider.rs·claude.rs·codex.rs·agy.rs | 실측 문구 고정본 → 인증 방식별 분류 표(E_LIMIT·E_LOGIN·E_KEY·E_CLI)·봉투 해제 | T6.1 순수 |
| H8 | ai run + 오류 코드 | ai run.rs·fake_cli.rs·mod.rs·error.rs | 가짜 CLI 로 8원인 각각 재현 → 코드·params, 키 env 는 API 키 방식에만 | T6.1 |
| H9 ∥ | storage tmp·ID 이동 | storage tmp.rs·id.rs·mod.rs·presets/id.rs(삭제)·presets/store.rs(import) | tmp 비우기·copy_asset·ID 공용화 후 presets 테스트 그대로 통과 | 규약 |
| H10 | PDF 스파이크(runner+implementer) | (scratch) | 후보 2종의 라이선스·크기·첫 페이지 PNG 결과 표 → 질문 4 | — |
| H11 | assets 모듈 | assets/mod.rs·image.rs·pdf.rs·lib.rs | 형식·크기 거부, SVG 정리본 저장, 손상·비호환 .ai E_FILE_BROKEN, tmp 시작·종료 비움 | T5.3·T5.10 |
| H12 | templates 모듈 | templates/mod.rs·store.rs·builtin.rs·resources/templates/builtin.json·lib.rs | 첫 실행 10종·방향 분류, 저장 → 목록, 기본 삭제 E_READONLY, 이름 오류 | T4.1·T4.3·T4.2(백엔드) |
| H13 | jobs 선택·배정 | jobs/select.rs·pick.rs·mod.rs(타입)·ai/overview.rs(usable 공개) | 자동/지정·E_NO_PROVIDER·다른 제공자 대상·API 키 표시 조건·서로 다른 템플릿 배정 표 | T5.7·T6.4·T6.5·T6.6·T5.1 |
| H14 ∥ | jobs 프롬프트 | jobs/prompt.rs·mod.rs | 브랜드 킷·템플릿 뼈대·첨부 설명·이미지 텍스트 대체 포함, 256KiB 상한 | T5.4 |
| H15 | jobs 생성 흐름 | jobs/generate.rs·generate_tests.rs·mod.rs | Run 대역으로 1~4안·일부 성공 M/N·형식 오류 1회 재요청 후 성공/E_BAD_RESPONSE·직접 선택 같은 템플릿 | T5.1·T5.2·T5.5·T6.3·T5.8 |
| H16 | jobs 명령·Channel | jobs/mod.rs·events.rs·lib.rs | 가짜 CLI 로 이벤트 순서, 취소 → E_CANCELLED·프로세스 0, 동시 2번째 거부 | T6.2·T6.7(백엔드) |
| H17 ∥ | projects 저장소 | projects/mod.rs·store.rs·store_tests.rs | 생성 rename·목록 손상 격리·같은 이름 2개·삭제 폴더만·저장 후 새 Store 동일·프리셋 복사본 불변 | T10.1·T10.3·T10.4·T10.5·T3.6 |
| H18 | projects 명령 | projects/commands.rs·mod.rs·lib.rs | create(tmp 자산 복사·검증)·save_design·rename(E_FILENAME)·reapply(refit) | T10.6·T10.2(백엔드 E_SAVE) |
| H19 ∥ | fonts_layout | fonts/layout.rs·fonts/mod.rs·lib.rs | 텍스트 묶음 → 골든 fixture 와 같은 줄, 개수·길이 상한 | T9.8 기반 |
| H20 | CSP | tauri.conf.json | CSP 켠 뒤 Linux 스모크 첫 화면·popasset 이미지/폰트 | T1.1(Linux) |
| H21 | ipc jobs·assets | ipc/jobs.ts·assets.ts·index.ts·ipc.test.ts | 명령 이름·인자·Channel 구독 해제·업로드 헤더 | 규약 |
| H22 ∥ | ipc templates·projects·fonts.layout | ipc/templates.ts·projects.ts·fonts.ts·index.ts·ipc.test.ts | 명령 이름·인자·실패 로그 | 규약 |
| H23 | canvas DesignView | canvas/DesignView.tsx·svg.ts·index.ts·DesignView.test.tsx·eslint.config.js | fixture 시안 → SVG 구조(줄별 text·회전·cover/contain), canvas 의 ipc import 를 lint 가 막음 | 규약 |
| H24 ∥ | canvas 레이아웃·폰트 | canvas/layoutMemo.ts·fontFaces.ts·canvas.test.ts | 같은 키 재호출 없음·LRU 500·폰트 버전 변경 시 비움 | R5 |
| H25 | shell 전환 | ui/nav.ts·shell/AppFrame.tsx·screens.ts·AppFrame.test.tsx | navigate(editor, id) 로 projectId 가 화면에 전달 | 규약 |
| H26 | generate 폼·갤러리 | features/generate/GenerateScreen.tsx·GenerateForm.tsx·TemplateGallery.tsx·generateDraft.ts·generate.test.tsx | 시안 수 0·1·4·5, 프롬프트 빈칸 비활성, 기본/내 템플릿 묶음·방향 다름 | T5.2·T4.1·T4.4 |
| H27 | generate 첨부 | features/generate/Attachments.tsx·Attachments.test.tsx·GenerateForm.tsx | 형식·크기·개수 즉시 거부, E_FILE_BROKEN 빼고 진행 확인 | T5.3(화면) |
| H28 | generate 진행·실패 | features/generate/useGenerateJob.ts·ProgressPanel.tsx·FailPanel.tsx·job.test.tsx | 8원인 메시지·버튼 표시 규칙·취소 → 폼 복귀·입력·첨부 보존 | T6.1·T6.5·T6.6·T6.7 |
| H29 | generate 결과 | features/generate/ResultGallery.tsx·VariantCard.tsx·result.test.tsx·index.ts | N 카드·M/N 문구·배지 3종·텍스트 대체 표시·선택 → create → editor | T5.1·T5.5·T5.6(화면) |
| H30 ∥ | projects 화면 | features/projects/ProjectsScreen.tsx·ProjectCard.tsx·RenameDialog.tsx·index.ts·projects.test.tsx | 목록·열 수 없음·이름 오류·삭제 확인 문구 | T10.3·T10.4·T10.5(화면) |
| H31 | editor 자리 | features/editor/EditorScreen.tsx·SaveTemplateDialog.tsx·index.ts·editor.test.tsx | 읽기 전용 보기·재적용(원본 없으면 비활성)·내 템플릿 저장 → 생성 화면에 표시 | T4.2·T10.6(화면) |
| H32 ∥ | 자동 저장 훅·상태줄 | features/editor/useAutosave.ts·SaveStatus.tsx·autosave.test.ts·shell/StatusBar.tsx | 1초 안 시작·실패 E_SAVE·30초 재시도(가짜 타이머) | T10.2 |
| H33 | 기본 10종 승인 반복 | resources/templates/builtin.json | 사용자 승인(spec F4 에 날짜) | T4.1 |
| H34 | 60초 측정 | jobs/real_cli_bench.rs(+runner 실행) | claude 3안 5회 중앙값 ≤ 60초, ai-cli.md 기록 | F5 완료 기준 |

- 의존: H1 → H5 · H4 → H5 → H15 · H6·H7 → H8 → H16 · H9 → H11·H17 · H12·H13·H14 → H15 → H16 · H17 → H18 · H21·H22 는 H16·H18·H12 의 DTO 확정 뒤 · H23 → H24 → H26~H31 · H25 → H29·H31 · H10 → H11 의 pdf.rs(스파이크 전이면 pdf.rs 는 "참고 전달만"으로 두고 뒤에 보강)
- F 완료 판정: F6 의 "남은 프로세스 0(Windows 러너)" 은 단계 7. F10 T10.1 "편집 뒤 강제 종료" 는 직접 편집이 단계 5 라 이번엔 백엔드 저장·훅까지 → F10 상태 줄은 `완료(단계 4 — T10.1 편집 경로는 단계 5)` 꼴 [제안]

## 10. 사용자에게 물을 결정 (권장 먼저)
1. **진행 단계 4개**: (권장) 세 제공자 모두 "단계 구분 불가"로 경과 초 + 막대만 — 가짜 단계 없음 / 앱 단계에 맞춰 표시(템플릿 선택 = 호출 전, 레이아웃·문구 = 호출 중 하나로, 렌더 = 정규화) / claude 스트리밍 출력에서 단계 추정(복잡, 시간 증가)
2. **기본 10종 승인 방식**: (권장) 앱 갤러리에서 직접 보고 승인 — 실제 렌더 그대로, 갤러리(H26) 뒤 / 개발 테스트로 PNG 시트를 만들어 확인 — 더 일찍, 화면과 미세 차이 / 디자인 방향(색·배치 예시)을 사용자가 먼저 준다
3. **편집기 없이 "내 템플릿 저장"**: (권장) 단계 4 에 읽기 전용 편집 화면 자리 + 저장 버튼(F4 를 단계 4 에 완료) / 생성 카드에서 바로 저장(명세 입력 변경) / 단계 5 로 미룸(F4 는 단계 5 완료)
4. **PDF/.ai 첫 페이지 → 배경**: (권장) H10 스파이크 결과를 보고 고름 / pdfium 동봉(확실, 설치 파일 증가 [추정 수 MB]) / 이번엔 참고 전달만, 배경 사용은 뒤로(명세 변경)
5. **N안 받는 방식**: (권장) 한 번 호출로 N안(한도·시간 절약, 일부 성공 = 정규화 실패 안만 빠짐) / 안마다 병렬 호출(독립 실패, 한도 N배)
6. **60초 측정에 실제 계정 사용**: (권장) 이 머신의 claude 로그인으로 5회(3안 × 5) 실행 / 사용자가 직접 실행하고 결과만 기록 / 단계 7 Windows 에서 한 번에
7. **jobs → settings 의존 추가(경계 변경)**: (권장) 직접 의존 1함수 — D3 에 절 추가 / boot 가 함수를 주입(D3 불변, 간접층 1개)
8. **템플릿 직접 선택 때 배치가 5% 미만으로 겹치는 안**: (권장) 그대로 표시(문구 변형도 변형) / 형식 오류처럼 1회 재요청 / 앱이 배치를 조금 옮김

## 11. open issues · 확인 못 한 것
- codex `exec` 의 stdin 프롬프트·git 저장소 밖 옵션·출력 스키마 엄격 모드(모든 칸 required) 호환 [모름] — 스키마를 nullable 평평한 꼴로 쓰고 단계 7 확인
- claude `--json-schema` 의 길이·Windows `.cmd` 인용 [모름], 도구 제한 옵션 [모름], 한도·키 거부 실제 문자열 [추정]
- agy 실행 출력 형식·인증 실패 문구 [모름](ai-cli.md 는 gemini 로 대신 측정)
- 첨부 픽셀 수 상한(디코드 폭탄)은 로드맵상 단계 5~6 이지만 F5 첨부가 먼저 들어온다 → H11 에 헤더 픽셀 상한을 넣을지 메인 결정
- 프로젝트 기본 이름의 금지 문자 처리, 시도별 180초 여부, 재적용 두 파일 사이 복구는 [제안] — 메인 결정 후 F 에 적기
- 새 모듈 안내 초안(templates·assets·jobs·projects·canvas·features/generate·projects·editor)은 이 파일에 넣지 않았다(분량) — 폴더 생성 발주 전에 별도
- 읽지 않은 것: prototype editor.html·projects.html 본문, ai claude/codex/agy.rs 본문, settings store, fonts/store.rs, ui messages.ts
