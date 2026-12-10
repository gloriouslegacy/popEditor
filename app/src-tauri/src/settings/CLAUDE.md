# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(formatVersion 2: AI 구독 우선순위·쓰지 않음·연결별 모델·강도·ChatGPT 등록 정보·일반 항목, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목 추가 때 수정된다
설계: docs/design/connect.md V-3(형식·이전 규칙) · docs/nav-drafts/f2-ai-structure.md(구조안 A) · docs/design/baseline.md D3·D5·D6-1 · spec F2·F12
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_auth`(P6 에서 지움)·`settings_save_key`·`settings_delete_key`·`settings_unlock_keys`·`settings_set_model(provider, model|null, effort|null)`(반환 `AiOverview`) · 상태 `SettingsStore`(boot 가 manage) · `Prefs::choice(id)`(jobs 가 읽음)

의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·overview·keys·conn·PROVIDERS·`model` 카탈로그·validate·normalize), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs | `SettingsStore`(load·get·set_order·set_auth·set_model)·`Prefs{order, disabled, models, chatgpt, general, auth}`(auth 는 메모리 임시 칸 — P6 에서 지움)·`Chatgpt{client_id, host_id: Option, notice_seen}`·`ModelPref`·`Prefs::choice`·재수출 |
| store.rs · store_tests.rs | 읽기(formatVersion 먼저: 1 → migrate, 2 → 칸마다 관용, 3 이상 → 기본값·저장 거부)·정규화(모르는 id 버림·중복 첫 번째만·빠진 구독 뒤에)·깨진 JSON 만 `.corrupt`·첫 저장 때 v1 원본 `.bak` 후 v2 원자적 쓰기(.bak 실패면 E_SAVE, v1 그대로)·hostId `urn:uuid:` 생성(난수 실패면 WARN·None) |
| migrate.rs | 순수 `v1_to_v2`: chatgpt 를 claude 바로 뒤(없으면 맨 앞)·auth 버림, 모르는 값 id 목록 반환(store 가 WARN)·models 는 claude·codex·agy 만, 키 연결은 기본값 |
| general.rs | `General{theme System/Dark/Light, chat_font Small/Medium/Large, spellcheck, auto_update}` 기본 시스템 설정·보통·켬·켬, 모르는 값은 그 칸만 기본값 + WARN |
| commands.rs · boundary.rs | 명령·종단 `finish`·`KEY_AUTH` 직렬화 락 / `KeyStore`·`OsKeys`·`Status` 트레이트(테스트 대역 자리) |
| model_commands.rs | `settings_set_model` — `ai::model::validate`(목록 밖·미지원 강도 E_FORMAT{field}) → 저장, 실패 E_SAVE·메모리 유지 |
| dto.rs | `AiOverview`/`ProviderRowDto`(키는 `keyLast4` 만, `keySupported`, `keyLocked`, `unusableReason`, `choice{…}`)·enum 문자열 변환 — P6 에서 v2(연결 8종) |
| commands_tests.rs | 명령 테스트(FakeKeys·FakeStatus) |

규칙
- 형식 변경은 formatVersion 올리고 migrate. 칸 추가는 버전 그대로. 읽기는 파일을 다시 쓰지 않는다(다음 저장 때 정규화 값이 남음)
- 모델·강도는 카탈로그 값만(argv 로 감). 저장 경계 validate, 읽기 경계 normalize
- 키 원문·끝 4자리를 파일에 저장하지 않는다. 키가 잠겨 있으면 저장·삭제는 창 없이 E_KEYSTORE, 잠금 해제 창은 시작 때 한 번과 `settings_unlock_keys` 뿐
- 쓰기 실패 → E_SAVE(화면 값 원복은 화면 몫). 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC), 키 변경 명령은 `KEY_AUTH` 락으로 검사~저장 직렬화
- 실패 로그(D6-1): 자리 로그 없이 원인 실음, `finish` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구만 자리 WARN. 원인에 키 원문 금지
- 첫 확인이 끝나기 전 배지 `checking`, get 은 `start_once` 와 첫 확인을 기다림
테스트: `cargo test -p popeditor settings::` — T2.2·T2.3·T2.6·T2.8·T2.9·T12.9·T12.23·T12.24·T12.25(v1 이전·.bak·관용 읽기·일반 기본값·왕복), 쓰기 실패 Error+원인
