# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(F2 AI 우선순위·인증 방식, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목 추가 때 수정된다
설계: docs/nav-drafts/f2-ai-structure.md(구조안 A, 2026-12-05 사용자 확정) · docs/design/baseline.md D3·D6-1 · spec F2
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_auth`·`settings_save_key`·`settings_delete_key`·`settings_unlock_keys`(반환 `AiOverview`) · 상태 `SettingsStore`(boot 가 manage)

의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 첫 확인)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(StatusCache·overview·keys·PROVIDERS), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs | `SettingsStore`(load·get·set_order·set_auth)·AuthMode·재수출 |
| store.rs | 읽기·원자적 쓰기·정규화(모르는 id 버림, 빠진 id 뒤에 붙임)·손상 시 `.corrupt` 백업·기본값 (인라인 테스트 포함 409줄 — 늘릴 때 테스트 분리) |
| commands.rs | 명령 7개·종단 `finish`·`KeyStore`·`Status` 트레이트(테스트 대역 자리)·`KEY_AUTH` 직렬화 락 (350줄 꽉 참 — 늘릴 때 분리) |
| dto.rs | `AiOverview`/`ProviderRowDto`(키는 `keyLast4` 만, `keySupported` = key_env 유무, `keyLocked`, `unusableReason`)·enum 문자열 변환. commands 의 하위 모듈(`#[path]`) |
| commands_tests.rs | 명령 테스트(FakeKeys·FakeStatus) |

규칙
- 파일 형식 `{formatVersion:1, ai:{order:[..], auth:{id:"account"|"apiKey"}}}` — 형식 변경은 formatVersion 올리고 마이그레이션
- 키 원문·끝 4자리를 파일에 저장하지 않는다(끝 4자리는 만들 때 저장소에서 계산, 읽기 실패면 그 행만 키 없음 + WARN·원인)
- 쓰기 실패 → E_SAVE(화면 값 원복은 화면 몫). 키 저장 실패 → E_KEYSTORE, 인증 방식 그대로. 키 저장 성공해도 인증 방식 자동 변경 없음
- 키가 잠겨 있으면 저장·삭제는 창 없이 E_KEYSTORE 로 거부. 잠금 해제 창은 시작 때 한 번과 `settings_unlock_keys` 뿐(저장된 키가 없는 잠긴 저장소는 저장이 창을 띄움). `settings_unlock_keys` 는 `KEY_AUTH` 를 잡지 않는다
- 키 없으면 API 키 방식 거부(읽기 실패도 거부). API 키 방식에서 키 삭제 → 계정 로그인 저장 먼저, 그다음 키 삭제
- 명령은 전부 async + `spawn_blocking`(JoinError → E_IPC, 원인은 고정 문구 `task join failed panic=…`). 키·인증 변경 명령은 `KEY_AUTH` 락으로 검사~저장 직렬화
- 실패 로그(D6-1): 자리 로그 없이 원인 실음, `finish` 한 줄(형식 거부 INFO, E_SAVE·E_KEYSTORE·E_IPC ERROR). 기본값 복구만 자리 WARN. 원인에 키 원문 금지
- 첫 확인이 끝나기 전 배지 `checking`(화면 `AI: 확인 중`), get 은 `start_once` 와 첫 확인을 기다림
테스트: `cargo test -p popeditor settings::` — 저장 → 새 Store 로 다시 읽기 동일(T2.2), DTO·파일에 표식 키 없음(T2.3), 키 없이 API 키 방식 거부(T2.6), 잠김·잠금 풀기(T2.8), 쓰기 실패 Error+원인
