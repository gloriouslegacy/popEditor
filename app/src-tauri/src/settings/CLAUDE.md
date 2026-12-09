# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(F2 AI 우선순위·인증 방식·제공자별 모델·추론 강도, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목 추가 때 수정된다
설계: docs/nav-drafts/f2-ai-structure.md(구조안 A, 2026-12-05 사용자 확정) · docs/design/baseline.md D3·D6-1 · spec F2(모델·강도 2026-12-09)
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_auth`·`settings_save_key`·`settings_delete_key`·`settings_unlock_keys`·`settings_set_model(provider, model|null, effort|null)`(반환 `AiOverview`) · 상태 `SettingsStore`(boot 가 manage) · `Prefs::choice(id)`(jobs 가 읽음)

의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 첫 확인)·jobs(get 읽기만)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·overview·keys·PROVIDERS·`model` 카탈로그·validate·normalize), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs | `SettingsStore`(load·get·set_order·set_auth·set_model)·AuthMode·`Prefs.models`·`ModelPref`·`Prefs::choice`·재수출. 저장 성공 INFO 에 order·auth·models(정규화 값) |
| store.rs · store_tests.rs | 읽기·원자적 쓰기·정규화(모르는 id 버림, 빠진 id 뒤에 붙임, 모델·강도는 카탈로그 밖이면 기본)·손상 시 `.corrupt` 백업·기본값 |
| commands.rs · boundary.rs | 명령·종단 `finish`·`KEY_AUTH` 직렬화 락 / `KeyStore`·`OsKeys`·`Status` 트레이트(테스트 대역 자리, commands 하위 모듈) |
| model_commands.rs | `settings_set_model` — `ai::model::validate`(목록 밖·미지원 강도 E_FORMAT{field}) → 저장, 실패 E_SAVE·메모리 유지 |
| dto.rs | `AiOverview`/`ProviderRowDto`(키는 `keyLast4` 만, `keySupported`, `keyLocked`, `unusableReason`, `choice{model, effort, models, efforts}` — models 에 CLI 기본값 없음, efforts 비면 지원 안 함)·enum 문자열 변환. commands 하위 모듈 |
| commands_tests.rs | 명령 테스트(FakeKeys·FakeStatus) |

규칙
- 파일 형식 `{formatVersion:1, ai:{order:[..], auth:{id:"account"|"apiKey"}, models:{id:{model, effort}}}}` — models 는 칸 추가(옛 파일은 CLI 기본값·claude low, formatVersion 그대로). 그 밖 형식 변경은 formatVersion 올리고 마이그레이션. 읽기는 다시 쓰지 않고, 다음 저장 때 정규화 값이 파일에 남는다
- 모델·강도는 카탈로그 값만(argv 로 감). 저장 경계 validate, 읽기 경계 normalize
- 키 원문·끝 4자리를 파일에 저장하지 않는다(끝 4자리는 만들 때 저장소에서 계산, 읽기 실패면 그 행만 키 없음 + WARN·원인)
- 쓰기 실패 → E_SAVE(화면 값 원복은 화면 몫). 키 저장 실패 → E_KEYSTORE, 인증 방식 그대로. 키 저장 성공해도 인증 방식 자동 변경 없음
- 키가 잠겨 있으면 저장·삭제는 창 없이 E_KEYSTORE. 잠금 해제 창은 시작 때 한 번과 `settings_unlock_keys` 뿐. `settings_unlock_keys` 는 `KEY_AUTH` 를 잡지 않는다
- 키 없으면 API 키 방식 거부(읽기 실패도). API 키 방식에서 키 삭제 → 계정 로그인 저장 먼저, 그다음 키 삭제
- 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC). 키·인증 변경 명령은 `KEY_AUTH` 락으로 검사~저장 직렬화
- 실패 로그(D6-1): 자리 로그 없이 원인 실음, `finish` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구만 자리 WARN. 원인에 키 원문 금지
- 첫 확인이 끝나기 전 배지 `checking`, get 은 `start_once` 와 첫 확인을 기다림
테스트: `cargo test -p popeditor settings::` — T2.2·T2.3·T2.6·T2.8·T2.9(모델·강도 저장·재시작·정규화·E_FORMAT·옛 파일), 쓰기 실패 Error+원인
