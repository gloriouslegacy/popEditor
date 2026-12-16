# baseline 구조 기준선 — 모듈 경계·의존 방향·공통 규칙
상태: 확정      날짜: 2026-12-04

## 조건

- C1·C8: Tauri 2, 화면 React+TS(표시·편집만), Rust 백엔드(AI CLI 실행·렌더·파일 저장). 서버·포트 없음.
- C9·V5: 1단계 Windows·Linux(2026-12-09 사용자 확정, Mac 은 지금 배포하지 않고 가능성만), 이후 Mac·Android — OS 차이가 Windows 전용 코드로 굳지 않게.
- V1 출력 형식 / V2 입력 종류 / V3 AI 제공자 / V4 템플릿·프리셋(데이터) 이 늘어난다.
- Q3 로컬 보존·실패해도 작업 유지, Q4 API 키 가림·키는 화면으로 보내지 않음.
- 명세 공통: 오류 코드 표, "오류는 화면 메시지와 앱 로그에 함께", 데이터 폴더 = Windows `%APPDATA%\<앱 식별자>`, Linux `$XDG_DATA_HOME/<앱 식별자>`.
- 외부 I/O: 파일(데이터 폴더·출력 폴더), OS 자격 증명 저장소, 자식 프로세스(AI CLI), 네트워크(업데이트 피드), OS 대화상자, 시계(`{date}`·수정 시각), 난수(내부 ID).

## 결정

### D1 두 쪽과 그 사이 경계 — 지금 도입
- 화면(`app/src`, React) 은 **표시·입력 검증·편집 상태**만. 파일·프로세스·네트워크·키 접근 금지.
- 백엔드(`app/src-tauri`, Rust) 가 모든 외부 I/O 를 맡는다.
- 경계는 **Tauri 명령(invoke) + 이벤트/Channel** 하나뿐. 화면에서 `@tauri-apps/*` 를 import 하는 곳은 `app/src/ipc/` 하나(로그 플러그인 JS 포함).
- 명령 이름 `<모듈>_<동사>` snake_case(예 `update_check`). 반환 `Result<T, AppError>`, AppError 직렬화 = `{ code, message, params }`.
- 오래 걸리는 작업(F5~F9)의 진행 보고: 도입 조건 F5 착수 — 작업 ID 를 돌려주고 진행은 `tauri::ipc::Channel` 로(요청별 스트림, 전역 이벤트보다 누수가 적음).
- 명령·타입 자동 생성(tauri-specta 등): 도입 조건 — 명령 15개 초과 또는 TS/Rust 타입 불일치 결함 1건 발생.

### D2 화면(React) 모듈과 의존 방향 — 지금 도입
`shell → features → (ipc, ui, canvas, domain)`, `canvas → domain`, `ipc → domain`, `ui`·`domain` 은 아무것도 import 하지 않는다(react 제외).
- `shell/`: 앱 창 껍데기(사이드바·상태줄·알림줄)와 화면 전환 등록표. F1 업데이트 알림줄 포함.
- `features/<화면>/`: 화면 하나 = 폴더 하나. 다른 feature 는 그 폴더의 `index.ts` 로만 import(내부 파일 직접 참조 금지).
- `ipc/`: 백엔드 명령 래퍼(타입 붙인 함수). 실패를 로그로 남기는 유일한 지점.
- `ui/`: 공통 컴포넌트·스타일 토큰·메시지 포맷(`app/shared/messages.ko.json` 소비).
- `domain/`: TS 도메인 타입(시안·프리셋…). Rust core 타입에서 ts-rs 로 생성(`domain/gen/`, design-format.md F1). 도입 조건 F3 착수.
- `canvas/`: 시안을 SVG 로 그리는 화면 모듈(`DesignView` — Design + 레이아웃을 props 로 받고 ipc 를 직접 부르지 않음, render.md R1). 의존 `features → canvas → domain`. 도입: 단계 4(F5 카드) 착수.
- 화면 전환은 shell 의 상태 하나(라우터 라이브러리 없음). 도입 조건: 화면 안 하위 경로·뒤로가기 요구가 생기면 react-router.
- 전역 상태 라이브러리 없음(React state·context). 도입 조건: F8 편집기 상태가 3개 이상 화면에서 공유되면 Zustand 검토.
- 스타일: 전역 토큰 `ui/tokens.css` + 컴포넌트별 CSS Modules. `prototype/` 은 import 금지 — 모양은 손으로 옮겨 다시 쓴다.

### D3 백엔드(Rust) 모듈과 의존 방향 — 지금 도입(1단계 전체, F1 뼈대 단계는 ★)
안쪽부터: `domain` ← 기능 모듈 ← `boot`. 기능 모듈은 I/O 를 `storage`·`platform`·`ai` 를 통해서만 한다.

| 모듈 | 역할 | 의존 | 수정되는 때 |
|---|---|---|---|
| ★`boot`(lib.rs) | 플러그인·setup·명령 등록 조립 | 전부 | 플러그인·시작 순서·명령 추가 |
| ★`error` | AppError·코드·두 메시지 카탈로그(`shared/messages.{ko,en}.json`) 조회 — `Lang{Ko,En}`·`from_tag`(OS 언어 태그)·`from_arg`(화면 language 인자)·`text_in`·`message_in`·키 param 해석(F14, 2026-12-15, 단계 5.5b) | (없음) | 오류 코드·문구 추가(문구 추가 = 두 파일 같은 자리, 2026-12-15, 단계 5.5b) |
| ★`redact` | 키 가림 순수 함수 + 비밀값 등록부 + 자식 프로세스에 넘기지 않는 비밀 env 목록 `SECRET_ENVS`(ai CLI·assets PDF 자식 공용 단일 원천, 2026-12-15 사용자 확정) | (없음) | 가림 규칙·비밀 env 변경 |
| ★`logging` | 로그 플러그인 설정·한 줄 형식·세션 ID | redact | 로그 형식·회전 변경 |
| ★`platform` | OS 차이(치명 대화상자, 이후 자격 증명·프로세스 트리·알려진 폴더). Linux 전용은 `linux.rs`(GTK 대화상자·AppImage 환경변수)·`linux_cred.rs`(Secret Service 키링)로 나누고 `other.rs` 는 Unix 공통으로 유지(제안, nav-drafts/linux-release.md §3) | error | OS 추가(V5)·OS API 변경 |
| ★`storage` | 데이터 폴더 배치·생성·원자적 쓰기·JSON 읽기/쓰기·`meta.json` | error, platform | 폴더 배치·저장 방식 변경 |
| ★`update` | 업데이트 확인·설치 명령, 오류 → 코드 매핑 | error | 업데이트 정책 변경 |
| ★`smoke` | 환경변수로만 켜지는 스모크 모드 설정 읽기·표식 파일 쓰기. 데이터 폴더·피드 덮어쓰기 값은 `boot` 가 `storage`·`update` 에 인자로 넘김(두 모듈은 smoke 를 모름) | error, storage(write_atomic — 2026-12-04 D9a 반영) | 스모크 계약 변경 |
| `domain` | 시안·프리셋·템플릿 타입과 순수 검증·파일명 규칙 | (serde 만) | 도메인 규칙 변경 |
| `settings` | `settings.json`(formatVersion 2: 구독 우선순위·쓰지 않음·연결별 모델·강도·일반 항목·사용량 표시, 이후 마지막 출력 폴더)·`models-cache.json`(조회 모델 목록, 버려도 됨) + `settings_*` 명령(상태·키·로그인·모델 조회·사용량은 ai 경유) | storage, ai(`auth`·`usage`·`links` 포함), platform(`open_url` 만), domain (ai 는 2026-12-05 사용자 확정) | 설정 항목 추가 |
| `ai` | 연결 7종 표·고정 모델 카탈로그·제공자 trait + claude·codex·agy 어댑터·CLI 실행·상태 판정·오류 분류·키 정책. 하위 `ai/http`(HTTPS 직접 호출, API 키 3사·OpenRouter)·`ai/auth`(CLI·OpenRouter 로그인)·`ai/usage`(사용량 F13) | platform, redact, error, domain(limits), render(`image_fit`, `ai/http` 만), reqwest·rustls·tokio(`ai/http` 만) | 연결 추가(V3)·CLI 출력·회사 API 변화 |
| `fonts` | 내장·업로드 폰트 목록·검증·저장·폰트 메모리 캐시·`fonts_layout` | storage, domain, render | 폰트 규칙 |
| `presets` | 프리셋 CRUD·로고 | storage, domain, render(svg_clean) | 프리셋 항목(V4) |
| `templates` | 기본 10종(내장 데이터)·내 템플릿 | storage, domain | 템플릿 항목(V4) |
| `assets` | 첨부 가져오기(종류별 importer, V2)·SVG 정리(`render::svg_clean` 호출)·임시 폴더 | storage, domain, render, platform, redact(`SECRET_ENVS`, PDF 자식 env 지우기) (platform 간선 표기 2026-12-15, 단계 5.5b) | 입력 종류 추가 |
| `skills` | 스킬 저장·가져오기(폴더·zip·붙여넣기·깃허브)·내보내기·기본 4종·요청에 넣을 스킬 고르기(F15, 단계 5.6, 메인 결정 2026-12-15, `nav-drafts/s56-structure.md` §1-3) | storage(`write_atomic`·데이터 폴더), settings(`skill_prefs` 읽기·쓰기만), ai(`skill_source::fetch` 만), error(`text_in`·`from_arg`), domain(`popeditor_core::limits`), zip, tauri-plugin-dialog(명령 경계만) | 스킬 형식·가져오기 경로·기본 스킬 |
| `jobs` | AI 작업(F5 생성·F7 대화 수정) 조율·진행·취소·재시도 | ai, settings(읽기), presets, templates, assets, skills(`for_request`, 단계 5.6), domain, logging(`job_scope`, 2026-12-15, 단계 5.5b) | 생성·수정 흐름 |
| `projects` | 프로젝트 저장·열기·자동 저장·재적용 | storage, domain | 프로젝트 형식 |
| `export` | 형식별 Exporter(V1)·타일 분할·파일명 충돌 | fonts(`layout_bundle`), projects(`read`), settings(`last_dir`), storage(`write_new`·`put_asset`·tmp), domain, platform, render, assets(`TmpAssets::get` — 인쇄 그림 삭제 전 첨부 키 확인), boot 상태(`DataDir`) | 출력 형식 추가 |

- (단계 6) export 의 새 가로 의존은 projects(`read::open_for_export`·`read::asset` 만)·settings(`get_last_dir`·`set_last_dir` 만)·storage 다. 반대 방향(projects·settings·storage 가 export 를 앎)은 없다. assets·`DataDir` 는 구조안 밖 예외이고 이유는 인쇄 그림 지우기다. 구조 정리(`TmpAssets` 메서드로 옮겨 두 간선 없앰)는 부채(nav-drafts/s6-review.md §1-1).

- 크레이트 의존(render.md·design-format.md 확정): `domain` = `crates/core`(패키지 `popeditor-core`, serde 만), `crates/render`(패키지 `popeditor-render`, tauri 의존 없음, core 의존, 파일·시계 I/O 없음). 앱 크레이트 → render → core.

- 모듈 안 내부 파일은 `mod.rs` 에서 `pub(crate)` 로 공개한 항목만 쓴다(컴파일러가 내부 직접 참조를 막음).
- `domain` 은 tauri·파일·프로세스를 import 하지 않는다. 강제 수단: 도입 조건 F3 착수 — `app/src-tauri/crates/core`(워크스페이스 멤버, tauri 의존 없음)로 분리. 지금은 `src-tauri/Cargo.toml` 에 `[workspace]` 만 선언해 target 경로(`app/src-tauri/target`)를 미리 고정한다.
- 기능 모듈끼리는 `jobs → ai/presets/templates/assets` 외 가로 의존을 두지 않는다. 새 가로 의존은 이 문서에 절을 더한 뒤.
- 단계 5.5: `ai` 의 하위 `http`·`auth`·`usage` 는 `ai` 안에서만 쓰고 tauri·storage·settings 를 모른다(`ai/http` 는 `#[cfg]` 도 금지). `settings → ai(auth·usage·links)` 와 `jobs → ai(run·usage::UsageCache::resume)` 는 이 표의 의존이다. jobs 는 `settings` 를 `SettingsStore::get()`·`Prefs::choice` 읽기로만 쓴다
- (2026-12-05 메인 결정, nav-drafts/s4-structure.md §1) `jobs → settings` 읽기 의존 추가: 우선순위·인증 방식(`SettingsStore::get()`)만 읽어 자동 제공자·재시도 대상을 계산한다. jobs 는 settings 를 쓰지 않는다. projects 는 presets·jobs·assets 를 모른다(화면이 jobs 결과·최신 프리셋을 넘김).

- (단계 5.6, 메인 결정 2026-12-15, nav-drafts/s56-structure.md §1-3) 새 가로 의존 셋: `jobs → skills`(읽기만, `for_request`), `skills → settings`(기본 스킬 켜기 칸 `skill_prefs` 만), `skills → ai`(`skill_source` 만). settings·ai 는 skills 를 모른다(순환 없음). skills 는 jobs·presets·templates·assets·projects·fonts 를 모른다. 잠금 순서는 skills 락 → settings 락. `skills` 는 boot 가 `SkillStore` 를 manage 하고, 들어오는 의존은 boot·jobs 다.

### D4 인터페이스(trait) 위치 — 변경 축·I/O 경계에만
- `ai::Provider`(V3): 도입 조건 F2 착수 전 확정(C10 실측 뒤). 방향: `capabilities()`·`status(timeout 10s)`·`run(request, progress, cancel)`. 실행 타임아웃 180s(F6), 자동 재시도는 응답 형식 오류 1회만, 제공자 자동 전환 없음, 인증 = 계정 로그인 또는 환경변수 키(명령줄 금지). 측정: 작업 ID·제공자·경과 ms·종료 코드·분류 코드를 로그 한 줄로.
- CLI 방식/API 방식 교체(C8): `Provider` 구현체 두 종류로. API 방식 구현은 도입 조건: 사용자가 API 방식을 요구하거나 Android 단계.
- `export::Exporter`(V1), `assets::Importer`(V2): 형식이 이미 4종·3종이라 F9·F5 착수 때 지금 도입.
- `platform`: trait 아님. 같은 함수 시그니처를 `#[cfg(windows)]`/`#[cfg(not(windows))]` 파일로(한 빌드에 구현체 1개). Linux 전용 파일은 `#[cfg(target_os = "linux")]`, 그 크레이트는 `[target.'cfg(target_os = "linux")'.dependencies]` 에만 둔다(제안). `mod.rs` 시그니처는 그대로.
- 그 밖(저장소·설정·프로젝트 등): trait 없음. 도입 조건: 두 번째 구현체가 생기면.
- 시계·난수: trait 없음. 순수 함수는 `now`·ID 를 인자로 받고, 실제 값은 명령 경계에서 만든다.

### D5 데이터 소유권 — 지금 도입
- 데이터 폴더 배치는 `storage` 한 곳이 경로를 정의하고, 하위 폴더 내용은 각 모듈이 소유: `settings.json`·`models-cache.json`(settings, 단계 5.5: formatVersion 2, 없앤 연결의 칸은 읽을 때 버림, 키 원문·끝 4자리는 저장 안 함 — API 키·OpenRouter 키는 OS 키링 항목 4개에만) · `presets/`(presets) · `templates/`(templates) · `projects/<내부 ID>/`(projects) · `fonts/`(fonts) · `tmp/`(assets, 시작·종료 때 비움) · `skills/<이름>/SKILL.md`(skills, 단계 5.6, 메인 결정 2026-12-15 — 기본 스킬 켜기 칸만 `settings.json`).
- `meta.json { "formatVersion": 1 }` 을 F1 뼈대의 첫 실행부터 만든다. 저장 JSON 은 파일마다 `"v": 1`. **되돌리기 어려움(저장 데이터 형식)** — 바꿀 때는 읽기 쪽 확장 → 쓰기 전환 → 옛 형식 읽기 제거 순, 이전 버전 롤백 대비로 쓰기 전환 전 `<파일>.bak` 보관.
- 출력 폴더(데이터 폴더 밖)는 export 만 쓴다. 쓰기는 storage `write_new`(덮어쓰지 않는 원자적 쓰기). 인쇄 그림은 `tmp/` 에 put_asset — 인쇄 그림: export 가 tmp 에 넣고, 앞 인쇄 그림 하나는 export 가 지운다(AI 첨부와 같은 키면 남김). 그 밖의 비우기는 기존 시점. 구조 정리(`TmpAssets` 메서드로 옮김)는 부채(nav-drafts/s6-structure.md §2-2, s6-review.md §1-1).
- 쓰기는 모두 `<파일>.tmp` 쓰고 rename(원자적). API 키는 데이터 폴더·로그·화면 응답 어디에도 두지 않는다(F2).

### D6 공통 규칙 — 지금 도입
- **줄 수 상한**(경계 재검토 신호): TS/TSX·Rust 파일 350줄, 테스트 파일 500줄, 함수 50줄(React 컴포넌트 본문 80줄), CSS 300줄. 데이터 JSON 은 제외. Rust 단위 테스트가 길면 `<모듈>/tests.rs` 로 뺀다.
- **오류·문구 카탈로그**: `app/shared/messages.ko.json` 이 단일 원천(키 = 오류 코드·안내 ID, 값 = 명세 문구, 자리표시 `{name}`). Rust 는 `include_str!`, TS 는 JSON import. 양쪽 테스트가 "모든 코드에 문구가 있다"를 검사.
- **로그**: `tauri-plugin-log`(Rust `log` + JS 플러그인이 같은 파일). 위치 = OS 로그 폴더(Windows `%LOCALAPPDATA%\<식별자>\logs`, 데이터 폴더 실패와 무관하게 남도록 데이터 폴더 밖. Linux 는 데이터 폴더 안 `$XDG_DATA_HOME/<식별자>/logs` 라 로그 폴더 실패도 E_DATA_DIR 로 처리, 제안 nav-drafts/linux-release.md L3·L4). 파일 2MB 회전·5개 보관. 릴리스 Info, 개발 Debug.
- **로그 한 줄 형식**: `<RFC3339 로컬시각> <LEVEL> [s=<세션ID 8hex>] [j=<작업ID>] <target>: <메시지>` — 세션 ID 는 실행마다, 작업 ID 는 AI·출력 작업에만(F5~). 화면 쪽 실패 로그는 `ipc` 한 곳에서만 남기며, 백엔드가 이미 남긴 오류는 다시 남기지 않는다(D6-1).
- **키 가림**: 로그 포맷터가 모든 줄을 `redact` 에 통과(등록된 비밀값 + 패턴 `sk-…`·`AIza…` 등) → 끝 4자리 외 `*`. 화면으로 가는 오류 메시지의 바깥 원문(E_CLI 원문 등)은 그 값을 만드는 모듈(ai 등)이 `redact` 로 가린 뒤 params 로 넘긴다 — `error` 는 의존 없음 유지 (2026-12-04 메인 결정, D4 구현 반영). 4자 이하 비밀값은 전부 `*`. 화면·대화상자 표시는 F1 명세 문구대로 `코드: 문구` 형태(카탈로그 문구에는 코드 접두 없음).
- **오류 params**(2026-12-15, 단계 5.5b): 오류 params 는 문구 키·id·숫자만 싣는다(F14 T14.5). 언어별 글은 받는 쪽이 키로 풀어 쓴다.
- **CSP**: F1 뼈대 단계는 번들 자산만 읽으므로 `null`. 도입 조건 F5 착수(외부 SVG·AI 응답이 화면에 들어오기 전) — `default-src 'self'` 기반으로 켜고 스모크로 빈 화면 회귀 확인.
- **캐시**: 응답 시간(Q1)은 AI 호출이 지배해 캐시로 줄지 않음 → 도입 안 함. 예외 2개를 지금 정함: ① F2 CLI 상태는 시작 때·"다시 확인" 때만 조회해 메모리 보관(무효화 = 다시 확인·인증 방식 변경, 소유 = `ai`). ② 폰트 메트릭 캐시는 렌더 방식 결정 때 위치 결정.

### D6-1 실패 로그 레벨·중복 — 지금 도입 (2026-12-05 사용자 확정)
근거: `docs/archive/review-2026-12-05-logging.md`(점검 결함 9건). 상세(예외 자리 줄 번호·대안·분할)는 `docs/nav-drafts/log-policy.md`.
- **한 번, 의미 레벨**: 실패 하나는 로그 한 줄. 사람 조치 ERROR · 자동 복구 WARN · 사용자 입력 거부 INFO. 어떤 실패도 DEBUG 로만 남기지 않는다. 예외: 검증 전용 명령(`presets_validate` 등)이 돌려주는 거부 목록은 정상 결과라 DEBUG.
- **원인 칸**: `AppError` 에 `cause: Option<String>`(512자 자름, `.with_cause()`·`cause()`). 화면 응답 `{code,message,params}`·`Display` 에는 넣지 않는다(IPC 계약 불변). 가림은 로그 포맷터의 줄 전체 `redact`. `PartialEq` 는 code+params 만 비교.
- **레벨 고르기**: `error_codes!` 표에 코드마다 기본값(입력 거부류 INFO · 사람 조치류 ERROR, AI 환경 상태 E_LOGIN·E_KEY·E_CLI_MISSING·E_LIMIT 포함 ERROR). 같은 코드가 사람 조치 뜻일 때만 번역 지점이 `.fault()`(예: 자기 저장 파일 손상 E_FILE_BROKEN → ERROR, 업로드 손상은 INFO). AppError 에는 WARN 이 없다.
- **자리와 종단**: 번역 지점은 로그 없이 원인을 실어 올리고, 종단(명령 `finish`·ai `run finished`)이 `e.level()`·`e.for_log()` 로 한 줄. 오류를 반환하지 않는 경로만 자리에서 남긴다 — 기본값 복구·부수 정리 실패·백그라운드 확인 실패 WARN, 반환할 곳이 없는 최상위(boot abort·스모크 표식) ERROR.
- **AI**: 지금은 `run finished` 가 종단(Cancelled INFO, 그 밖 ERROR), `RunError` 에 원인 `why`. 도입 조건 F5(jobs 가 `ai::run` 호출): 종단을 jobs 로 옮기고 `run finished` 는 DEBUG 추적, 자동 재시도 첫 실패 WARN·최종 실패 ERROR 한 번.
- **스레드·락**: 락 포이즌은 `PoisonError::into_inner` 로 복구, 스레드 join 패닉은 오류로 번역(`expect` 금지).
- **화면**: `ipc` 가 `toAppError`(AppError 아니면 E_IPC)와 로그 헬퍼를 한 곳에서 낸다. 백엔드 오류는 다시 남기지 않고 E_IPC 만 ERROR, invoke 전 사전 입력 거부는 INFO 한 줄. `console.*` 금지 — eslint `no-console`(테스트 제외, `ui/messages.ts` DEV 줄만 예외 주석)·`no-empty`.
- **error 모듈 의존**: "의존 없음" = 크레이트 안 모듈을 import 하지 않음. 바깥 크레이트는 serde·serde_json·log(`log::Level` 반환).

### D7 해당 단계 착수 전 별도 결정(도입 조건)
- 시안 데이터 형식(요소 스키마·버전 필드) — F3 착수 전(F4·F5·F8·F9·F10 공통).
- 렌더 방식(편집기 표시와 PNG/PDF 줄바꿈 일치, T9.8) — F8 착수 전, F5 카드 미리보기도 이 결정을 따름.
- AI 연결 경계: **네트워크는 `ai` 모듈 안에서만 HTTPS** 로 쓴다. CLI 실행(구독 Claude·Codex·Antigravity)과 HTTPS 직접 호출(~~ChatGPT·~~ API 키 3사·OpenRouter — → 2026-12-15 ChatGPT 연결 없앰, ChatGPT 요금제는 Codex CLI 로만)을 함께 쓰고, 다른 모듈·화면은 네트워크를 직접 쓰지 않는다(예외: `update`). HTTPS 호출 코드는 `ai/http/` 한 곳, 호스트는 `ai/conn.rs` 허용 목록만(정확한 주소 예외: 사용량 조회 둘 `ai/http/usage.rs`, OpenRouter 키 교환 하나 `ai/http/auth_keys.rs`). 상세 `docs/design/connect.md` V-1 (2026-12-10 사용자 확정).
  - 스킬 가져오기(F15, 단계 5.6, 메인 결정 2026-12-15): `skills` 는 네트워크를 직접 쓰지 않는다. 깃허브 링크는 `ai/http/skill_fetch.rs` 경유, 정확한 주소 예외 호스트 `api.github.com` 하나(무인증 GET 한 번·리다이렉트 안 따라감·본문 1MiB·마감 30초). 폴더·zip·붙여넣기·링크는 모두 읽기 전에 크기·개수를 사전 검사하고(앞머리 64KiB·본문·파일 수·zip 풀린 크기·붙여넣기 2MB 등 한도는 `limits.json` 스킬 13키), 넘거나 애매하면 거부한다. 폴더 훑기는 링크를 따라가지 않고, 가져올 때 SKILL.md 외 파일은 버린다. 상세 `connect.md` V-1.
  - ~~AI 연결 경계: **CLI 실행만**으로 정했다(2026-12-05 사용자 확정, C10 실측 docs/design/ai-cli.md). 남은 일은 `Provider` 모양을 F2 구현 전에 확정하는 것이다.~~ → 단계 5.5 connect.md V-1 (2026-12-10 사용자 확정)
  - 실행 규칙: 프롬프트는 stdin 으로 넘긴다. 형식을 강제할 수 있는 CLI(claude·codex)는 스키마를 쓴다. 권한 우회 플래그는 쓰지 않는다. 작업 폴더는 임시 폴더다.

### D8 자동 검사 — 7종 전부 승인(2026-12-04 사용자), 첫 구현 단계에 설정
| 검사 | 명령(`app/` 기준) | 잡는 것 |
|---|---|---|
| TS 타입 | `npm run typecheck`(tsc --noEmit) | 타입 오류 |
| ESLint + 의존 방향 | `npm run lint` — typescript-eslint, react-hooks, `no-restricted-imports`(features·ui·domain 의 `@tauri-apps/*` 금지, 다른 feature 내부 경로 금지, `prototype/` 금지) | D2 위반 |
| 단위 테스트(화면) | `npm test`(Vitest + jsdom + Testing Library) | 화면 상태 |
| Rust 형식 | `cargo fmt --all --check` | 형식 |
| Rust 린트 | `cargo clippy --workspace --all-targets -- -D warnings` | 결함 냄새 |
| Rust 테스트 | `cargo test --workspace` | 백엔드 규칙 |
| Windows 스모크 | `app/scripts/smoke.ps1`(CI) | 설치·실행·첫 화면(release.md) |
Prettier 는 넣지 않는다(검사 1개 줄임). 도입 조건: 형식 차이 리뷰 지적이 반복되면.

### D9 모듈 안내 파일 — 전체 적용 승인(2026-12-04 사용자), 7개 작성 완료. 스위치는 사용자가 켬(`FABLE_REQUIRE_FOLDER_MD` 켬)
- 안내 파일 위치: `app/`, `app/src/shell`, `app/src/ipc`, `app/src/ui`, `app/src/features`, `app/src-tauri`, `.github/`. 초안 = `docs/nav-drafts/`.
- Rust 기능 모듈(`ai`·`export` 등)과 `app/src/domain` 은 폴더를 만드는 발주 전에 architect 가 초안을 추가한다.

## 근거

- C8 이 "React 는 표시·편집만"을 확정했고 F2 완료 기준이 "키 원문이 백엔드가 화면으로 보내는 데이터에 없음"을 요구 → 키·파일·프로세스를 Rust 에 두는 것은 선택이 아니라 조건.
- 경계를 `ipc/` 한 곳에 모으면 화면 테스트에서 백엔드를 모의하기 쉽고(Vitest), 명령 시그니처 변경이 한 폴더로 모인다.
- 변경 축별 수정 파일 수(목표): V3 제공자 추가 = `ai/<제공자>.rs` + 기능 표 1줄 + 설정 화면 표시 문구(2모듈) / V1 형식 추가 = core 저장 enum + `Exporter` 구현 + 두 화면 선택지(출력·프리셋) + 문구(여러 모듈 — 형식이 저장 데이터에 있어 피할 수 없음, s6-review.md §1-6) / V2 = `assets/<종류>.rs` + 생성 화면 / V4 = 데이터 파일만 / V5 = `platform/<os>.rs` + 번들 설정.
- 메시지 카탈로그 공유: E_DATA_DIR 은 화면이 뜨기 전 Rust 대화상자로, 나머지는 화면으로 나가므로 양쪽이 같은 문구를 써야 한다.

## 검토한 대안

| 대안 | 얻는 것 | 잃는 것 | 판정 |
|---|---|---|---|
| A. 화면 두껍게(JS 플러그인 fs·updater·shell 로 화면이 I/O 직접) | Rust 코드 적음, 화면 반복 빠름 | 키가 웹뷰에 닿음(F2 완료 기준 위반 위험), fs 권한 범위 설정 복잡, C8 위반 | 기각 |
| B. Cargo 워크스페이스 + 크레이트 다수(core·ai·export…)를 지금 | 의존 방향 컴파일 강제 | F1 뼈대 단계에 도메인 코드가 없어 빈 크레이트만 늘고 빌드 설정 실패 지점 증가 | 보류 — F3 에 core 1개만 |
| C. 오류 문구를 TS 에만, Rust 는 코드만 | 카탈로그 1벌·i18n 쉬움 | 화면 전 대화상자(E_DATA_DIR)·로그에 문구 없음 → Rust 에 하드코딩 중복 | 기각(공유 JSON 채택) |
| D. 로그 `tracing` + tracing-appender | 스팬으로 작업 상관 자연스러움 | JS 로그 연결 명령을 직접 만들어야 함, 설정 늘어남 | 도입 조건: F5 에서 작업 ID 로 상관 추적이 부족하다는 결함이 나오면 |
| E. 의존 검사에 dependency-cruiser | 그래프 규칙 표현력 | 도구 1개 더 | 기각 — ESLint 규칙으로 충분 |

## 결과

- 영향 모듈: 위 표 ★ 8개가 F1 뼈대 단계 범위(나머지는 이름만, 폴더 만들지 않음).
- 설정할 검사: D8 중 승인된 것. 줄 수 상한 D6. 로그 형식·세션/작업 ID D6.
- 명세 "배치" 칸은 구조 확정 후 메인이 1회 보강(F1 → `app/src-tauri` boot·storage·update·smoke, `app/src/shell`).
