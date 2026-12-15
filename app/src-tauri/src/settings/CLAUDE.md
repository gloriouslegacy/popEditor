# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(formatVersion 2: AI 구독 우선순위·쓰지 않음·연결별 모델·강도·ChatGPT 등록 정보·일반 항목·사용량 표시 설정, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목·로그인·사용량 명령이 바뀔 때 수정된다
설계: docs/design/connect.md V-2·V-3·공개 명령 표 · docs/nav-drafts/f2-ai-structure.md(구조안 A) · docs/nav-drafts/s55-p6b-split.md · docs/design/baseline.md D3·D5·D6-1 · spec F2·F12·F13
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`(구독 4개 정확히)·`settings_set_enabled`·`settings_save_key`·`settings_delete_key`(키 연결 anthropic·openai·google 만)·`settings_unlock_keys`·`settings_set_model` · 로그인 `settings_login`(Channel)·`settings_login_cancel`·`settings_login_code`·`settings_logout`·`settings_open_link` · F13 `settings_usage(provider, force)`·`settings_set_usage` · 상태 `SettingsStore` · `Prefs::choice(id)`(jobs)
의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·`board`·overview·keys·conn·PROVIDERS·`model`·`auth`·`links`·`usage::UsageCache`), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs · store.rs · store_tests.rs · migrate.rs · general.rs | `SettingsStore`·`Prefs`·`Chatgpt`·`ModelPref`·`Prefs::choice` / 읽기(v1 → migrate, v2 관용, 3 이상 기본값·저장 거부)·`.corrupt`·`.bak` 뒤 원자적 쓰기 / 순수 `v1_to_v2` / `General`(모르는 값은 그 칸만 기본값 + WARN) |
| commands.rs · boundary.rs · commands_tests.rs | 명령·`build`(AiOverview, 키링 조회는 연결 5개당 한 번)·종단 `finish`·키 변경 직렬화 락·`unlock_keys`(풀리면 `usage.invalidate("openrouter")`) / `KeyStore`·`OsKeys`·`Status` 트레이트 |
| conn_commands.rs · conn_tests.rs · model_commands.rs · dto.rs | `settings_set_enabled`·`check_key_id`·`board_dto` / `settings_set_model`(카탈로그 validate → 저장, E_SAVE) / `AiOverview`(옛 rows 칸은 화면 발주 뒤 지움 + v2 `conns[8]`·`usage` 표시 설정) |
| login_commands.rs · login_session.rs (+ login_tests·login_session_tests) | 로그인·로그아웃·코드 붙여넣기·링크 열기. 끝나면 `refresh_now` 와 그 연결 `usage.invalidate`(401 쉼도 풀림) |
| usage_commands.rs · usage_commands_tests.rs · usage_flush_tests.rs | `settings_usage`: 4개 id 만(E_FORMAT)·대상 아님이면 조회 없음·`get_with(id, force, cli = !busy || Http)`·`UsageRow{…, error(failed·denied·limited·outdated·keyLocked), deferred, hidden}`·원문 없음 / 생성·로그인 중 미룸·잠금 해제 |
| usage_prefs.rs · usage_prefs_tests.rs | `ai.subUsage`·`usageDisplay`·`usageFormat`·`usageHidden` 읽기(이상하면 기본값, subUsage 는 끔)·`settings_set_usage`(고정 값만, 실패 E_SAVE)·끔 때 구독 값 버림 |
규칙
- 형식 변경은 formatVersion 올리고 migrate. 칸 추가는 버전 그대로. 읽기는 파일을 다시 쓰지 않는다
- 모델·강도는 카탈로그 값만(argv 로 감). 저장 경계 validate, 읽기 경계 normalize
- 키 원문·끝 4자리를 파일에 저장하지 않는다. 끝 4자리는 API 키 연결만 화면에(ChatGPT·OpenRouter 토큰은 상태만). 키 잠김이면 저장·삭제는 창 없이 E_KEYSTORE. OpenRouter 토큰 저장·삭제(P19)가 생기면 그때 `usage.discard("openrouter")`
- 쓰기 실패 → E_SAVE. 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC), 키 변경은 락으로 검사~저장 직렬화. E_FORMAT field = IPC 인자 이름
- 실패 로그(D6-1): `finish` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구만 자리 WARN. 원인에 키 원문·사용량 원문 금지
테스트: `cargo test -p popeditor settings::` — T2.x·T12.9·T12.16·T12.23~T12.26 · 로그인(login_*) · T13.6·T13.10·T13.12·T13.14(usage_*)
