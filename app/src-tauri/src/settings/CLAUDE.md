# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(formatVersion 2: AI 구독 우선순위·쓰지 않음·연결별 모델·강도·ChatGPT 등록 정보·일반 항목, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목 추가 때 수정된다
설계: docs/design/connect.md V-2·V-3·공개 명령 표 · docs/nav-drafts/f2-ai-structure.md(구조안 A) · docs/nav-drafts/s55-p6b-split.md(auth 제거) · docs/design/baseline.md D3·D5·D6-1 · spec F2·F12
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`(구독 4개 정확히)·`settings_set_enabled(provider, enabled)`·`settings_save_key`·`settings_delete_key`(id: 키 연결 anthropic·openai·google 만)·`settings_unlock_keys`·`settings_set_model(provider, model|null, effort|null)`(연결 8종, 반환 `AiOverview`) · 상태 `SettingsStore` · `Prefs::choice(id)`(jobs)
의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·`board`·overview·keys·conn·PROVIDERS·`model`), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs | `SettingsStore`(load·get·set_order·set_model)·`Prefs{order, disabled, models, chatgpt, general}`·`Chatgpt{client_id, host_id: Option, notice_seen}`·`ModelPref`·`Prefs::choice`·재수출 |
| store.rs · store_tests.rs | 읽기(formatVersion 1 → migrate, 2 → 칸마다 관용·모르는 칸(옛 auth 포함) 버림, 3 이상 → 기본값·저장 거부)·정규화·깨진 JSON 만 `.corrupt`·첫 저장 때 v1 원본 `.bak` 후 v2 원자적 쓰기(.bak 실패면 E_SAVE)·hostId `urn:uuid:`(난수 실패면 WARN·None) |
| migrate.rs | 순수 `v1_to_v2`: chatgpt 를 claude 바로 뒤·auth 버림, 모르는 값 id 목록 반환(store 가 WARN) |
| general.rs | `General{theme System/Dark/Light, chat_font Small/Medium/Large, spellcheck, auto_update}`, 모르는 값은 그 칸만 기본값 + WARN |
| commands.rs · boundary.rs | 명령·`build`(AiOverview, 키링 조회는 연결 5개당 한 번)·종단 `finish`·키 변경 직렬화 락 / `KeyStore`·`OsKeys`·`Status` 트레이트 |
| conn_commands.rs · conn_tests.rs | `settings_set_enabled`·`check_key_id`(키 연결만)·`shown_keys`·`board_dto`(`ai::board` → 연결 8종 행·배지·자동 대상, 옛 행 키 표시는 같은 키링 항목 연결에서) / T12.25·T12.26·상태 9종·키링 잠김 |
| model_commands.rs | `settings_set_model` — `ai::model::validate`(목록 밖·미지원 강도 E_FORMAT{field}) → 저장, 실패 E_SAVE·메모리 유지 |
| dto.rs | `AiOverview`: 단계 5 칸(rows·badge·defaultProvider·order — 화면 발주 뒤 지움) + v2 칸 `conns[8]{id, group, transport, state, lamp, auto, direct, keyLast4, keyLocked, imageInput, choice}`·`disabled`·`auto`·`connBadge`·`keyLocked` |
| commands_tests.rs | 명령 테스트(FakeKeys·FakeStatus), 키링 조회 횟수 고정 |
규칙
- 형식 변경은 formatVersion 올리고 migrate. 칸 추가는 버전 그대로. 읽기는 파일을 다시 쓰지 않는다
- 모델·강도는 카탈로그 값만(argv 로 감). 저장 경계 validate, 읽기 경계 normalize
- 키 원문·끝 4자리를 파일에 저장하지 않는다. 끝 4자리는 API 키 연결만 화면에(ChatGPT·OpenRouter 토큰은 상태만). 키 잠김이면 저장·삭제는 창 없이 E_KEYSTORE
- 쓰기 실패 → E_SAVE. 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC), 키 변경은 락으로 검사~저장 직렬화. E_FORMAT field = IPC 인자 이름
- 실패 로그(D6-1): `finish` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구만 자리 WARN. 원인에 키 원문 금지
테스트: `cargo test -p popeditor settings::` — T2.2·T2.3·T2.8·T2.9·T12.9·T12.16·T12.23~T12.26(v1 이전·.bak·관용 읽기·순서 4개·쓰지 않음·연결 8종 모델·배지)
