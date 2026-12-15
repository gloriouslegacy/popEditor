# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(formatVersion 2: AI 구독 우선순위·쓰지 않음·연결별 모델·강도·일반 항목·사용량 표시 설정, 이후 F9 마지막 출력 폴더)·`models-cache.json`(마지막 조회 모델 목록, 버려도 됨)과 `settings_*` 명령. 설정 항목·로그인·사용량·모델 조회 명령이 바뀔 때 수정된다
설계: docs/design/connect.md V-2·V-3(맨 위 ChatGPT 칸 버림 결정)·V-7·V-9·V-10(테마)·공개 명령 표 · docs/nav-drafts/f2-ai-structure.md(구조안 A) · docs/nav-drafts/s55-p6b-split.md · docs/nav-drafts/s55-chatgpt-removal.md · docs/design/baseline.md D3·D5·D6-1 · spec F2·F12·F13
공개 진입점: 명령 `settings_get`(AiOverview, `general` 칸 포함)·`settings_recheck`·`settings_set_order`(구독 3개 정확히)·`settings_set_enabled`·`settings_save_key`·`settings_delete_key`(키 연결 anthropic·openai·google 만)·`settings_unlock_keys`·`settings_set_model`·`settings_refresh_models`(HTTP 연결 4개만)·`settings_set_general`(theme·chatFont·spellcheck·autoUpdate) · 로그인 `settings_login`(Channel, claude·codex·openrouter)·`settings_login_cancel`(같은 셋)·`settings_login_code`(CLI 만)·`settings_logout`(CLI 로그아웃, openrouter 면 연결 해제)·`settings_open_link` · F13 `settings_usage(provider, force)`·`settings_set_usage` · 상태 `SettingsStore` · `Prefs::choice(id)`(jobs) · `window_theme(Theme)`(boot 창 생성)
의존
- 들어오는 것: boot(lib.rs 명령 등록·창 테마·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·`board`·overview·keys·conn·PROVIDERS·`model`·`fetched`(ids·put·refresh)·`auth`(cli_login·cli_logout·openrouter)·`links`·`usage::UsageCache`), platform(`open_url` — links::resolve 통과한 주소만), tauri(메인 창 `set_theme` 만), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈, 인가 주소(state 포함)를 화면 이벤트·오류 원인에 싣기, capabilities 늘리기

| 파일 | 역할 |
|---|---|
| mod.rs · store.rs · store_tests.rs · migrate.rs · general.rs | `SettingsStore`(load 첫 줄에 `model_cache::load` — settings.json 읽기 정규화보다 먼저)·`Prefs`·`ModelPref`·`Prefs::choice` / 읽기(v1 → migrate, v2 관용 — 연결 표에 없는 id·옛 `ai.chatgpt` 칸은 버리고 다음 저장 때 사라짐, 3 이상 기본값·저장 거부)·`.corrupt`·`.bak` 뒤 원자적 쓰기 / 순수 `v1_to_v2`(구독 claude→codex→agy, ChatGPT 안 끼움) / `General`(모르는 값은 그 칸만 기본값 + WARN). 명령 파일은 commands.rs 아래 `#[path]` `pub(super) mod`, 재수출은 mod.rs 한 곳 |
| commands.rs · boundary.rs · commands_tests.rs(+ key_leak_tests.rs) | 명령·`build`(AiOverview, 키링·등록부 조회는 연결당 한 번, 최상위 `modelsFailed`·`general`)·종단 `finish`·`run_unit`·키 변경 직렬화 락·`unlock_keys`(풀리면 `usage.invalidate("openrouter")`) / `KeyStore`·`OsKeys`·`Status` 트레이트 / T12.8 키 4종(save_key 3·save_login 1)을 실제 저장 경로로 넣고 데이터 폴더 파일·DTO·응답·오류에 표식 0(끝 4자리는 keyLast4 칸만) |
| conn_commands.rs · conn_tests.rs · dto.rs | `settings_set_enabled`·`check_key_id`·`board_dto` / `AiOverview`(옛 rows 칸은 화면 발주 뒤 지움 + v2 `conns[7]`·`usage` 표시 설정·`modelsFailed`·`general`)·`choice.models` = 고정 목록 순서 + 등록부 ID 이름순(HTTP 만) |
| general_commands.rs · general_tests.rs | `settings_set_general`: 인자 넷 모두 필수·목록 밖·자료형 오류 → E_FORMAT(field = 인자 이름) → 저장(E_SAVE 면 메모리 이전 값) → 메인 창 `set_theme`(실패·창 없음은 WARN 후 성공, 다음 시작 때 boot 가 맞춤) · 순수 `window_theme`(system → None) / T12.24(백엔드) |
| model_commands.rs · model_tests.rs | `settings_set_model`(카탈로그 ∪ 등록부 validate → 저장, E_SAVE) · `settings_refresh_models`: HTTP 연결 밖 E_FORMAT(조회 0회)·같은 연결 조회 중이면 요청 없이 현재 개요·성공 → 실패 표시 지움 + 캐시 저장·요청 뒤 실패(KeyRead·TooMany 포함) → `modelsFailed` 표시·이전 목록 유지·키 없음·잠김 → 요청 0회·표시 없음. 실패 집합은 세션 메모리 |
| model_cache.rs · model_cache_tests.rs | `models-cache.json {v:1, lists:{연결:{at, ids}}}`: `load`(쓰기 락 안, 일반 파일만, 1MiB·JSON 깨짐·`v` 없음 → 지움, `v` 숫자≠1 → 그대로 둠, 칸마다 `fetched::put` 거르기) · `save(dir, conn)`(락·다른 연결 칸 유지·1MiB 넘으면 안 씀·실패는 WARN 만) |
| login_session.rs | `Logins`(앱 전체 로그인·로그아웃 하나, `Held` Drop 이 자리 해제, `http_cancel` 은 begin 락 안에서 내리고 close 가 세움)·`start`(CLI)·`start_openrouter`(스레드 하나에서 `openrouter::login`)·`forward`(끝 이벤트 → 화면, 실패는 level·for_log 한 줄). 끝나면 CLI 는 `refresh_now`, OpenRouter 는 캐시 그대로 + 둘 다 `usage.invalidate`. 347줄 — 늘리려면 먼저 나눔 |
| login_commands.rs (+ login_tests·login_session_tests) | 로그인·로그아웃·코드 붙여넣기·링크 열기 명령. `open_login`: `links::resolve("login:openrouter")` → `platform::open_url`, 거부·실패는 E_LOGIN `card: L_AI_LOGIN_OPEN_FAILED`. OpenRouter 연결 해제 = 자리·키 변경 락·잠김 거부 → 키링 삭제 → `usage.discard` → 개요. switchAccount 는 OpenRouter 에서 무시(늘 새 키) |
| usage_commands.rs · usage_commands_tests.rs · usage_flush_tests.rs | `settings_usage`: 4개 id 만(E_FORMAT)·대상 아님이면 조회 없음·`get_with(id, force, cli = !busy || Http)`·`UsageRow{…, error(failed·denied·limited·outdated·keyLocked), deferred, hidden}`·원문 없음 / 생성·로그인 중 미룸·잠금 해제 |
| usage_prefs.rs · usage_prefs_tests.rs | `ai.subUsage`·`usageDisplay`·`usageFormat`·`usageHidden` 읽기(이상하면 기본값, subUsage 는 끔)·`settings_set_usage`(고정 값만, 실패 E_SAVE)·끔 때 구독 값 버림 |
규칙
- 형식 변경은 formatVersion 올리고 migrate. 칸 추가는 버전 그대로, 없앤 연결의 칸은 읽을 때 버림(버전 그대로, V-3 2026-12-15). 읽기는 파일을 다시 쓰지 않는다
- 모델·강도는 카탈로그 값(HTTP 연결은 + 거른 등록부 값)만. CLI 연결은 카탈로그만(argv 로 감). 저장 경계 validate, 읽기 경계 normalize
- 키 원문·끝 4자리를 파일에 저장하지 않는다. 끝 4자리는 API 키 연결만 화면에(OpenRouter 키는 상태만). 키 잠김이면 저장·삭제는 창 없이 E_KEYSTORE. 사용량: 로그인·키 교체 → `invalidate`, 로그아웃·키 삭제·연결 해제 → `discard`(ai/usage cache.rs 규칙)
- 로그인 카드 문구: 창 못 엶 `L_AI_LOGIN_OPEN_FAILED` · 확인 실패 `L_AI_LOGIN_VERIFY_FAILED`(코드는 E_LOGIN, F12 메인 결정 2026-12-10)
- 쓰기 실패 → E_SAVE. 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC), 키 변경은 락으로 검사~저장 직렬화. E_FORMAT field = IPC 인자 이름. `settings_set_general` 은 락 없음(화면이 순차 호출, 겹치면 테마 적용 순서가 바뀔 수 있음 — 받아들임)
- 실패 로그(D6-1): `finish`·`run_unit` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구·캐시 지움·창 테마 실패만 자리 WARN. 원인에 키 원문·사용량 원문·모델 ID 목록·인가 주소 금지(개수만)
테스트: `cargo test -p popeditor settings::` — T2.x·T12.7·T12.8(key_leak)·T12.9·T12.16·T12.23~T12.26(T12.24 일반 항목·T12.25 조회 모델 재시작 유지 포함) · 로그인(login_*, OpenRouter 성공·카드·취소·자리 공유·해제·허용 목록) · 모델(model_*) · T13.6·T13.10·T13.12·T13.14(usage_*) · 옛 v2 의 chatgpt 칸 버림·v1 이전 순서(store_tests) · 실제 창 테마는 화면 실행 때만
