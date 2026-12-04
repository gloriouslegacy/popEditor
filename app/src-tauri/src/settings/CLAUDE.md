# app/src-tauri/src/settings — 앱 설정 파일·설정 명령
역할: `settings.json`(F2 AI 우선순위·인증 방식, 이후 F9 마지막 출력 폴더)과 `settings_*` 명령. 설정 항목 추가 때 수정된다
설계: docs/nav-drafts/f2-ai-structure.md(구조안 A, 2026-12-05 사용자 확정) · docs/design/baseline.md D3 · spec F2
공개 진입점: 명령 `settings_get`·`settings_recheck`·`settings_set_order`·`settings_set_auth`·`settings_save_key`·`settings_delete_key` · 상태 `SettingsStore`(boot 가 manage)

의존
- 들어오는 것: boot(lib.rs 명령 등록·시작 때 백그라운드 상태 확인)
- 나가는 것: storage(`write_atomic`·데이터 폴더 경로), ai(상태·overview·keys), error
- 금지: CLI 직접 실행·자격 증명 API 직접 호출(ai·platform 경유), 다른 기능 모듈

| 파일 | 역할 |
|---|---|
| mod.rs | 명령·`SettingsStore` 상태·DTO(`AiOverview`, 키는 `key_last4` 만) |
| store.rs | 읽기·원자적 쓰기·정규화(모르는 id 버림, 빠진 id 뒤에 붙임)·손상 시 기본값 |

규칙
- 파일 형식 `{formatVersion:1, ai:{order:[..], auth:{id:"account"|"apiKey"}}}` — 제공자 id 는 문자열(V3 때 이 모듈 안 고침). 형식 변경은 되돌리기 어려움 → formatVersion 올리고 마이그레이션
- 키 원문·끝 4자리를 파일에 저장하지 않는다(끝 4자리는 확인 때 저장소에서 계산)
- 쓰기 실패 → E_SAVE, 화면 값 원복은 화면 몫. 키 저장 실패 → E_KEYSTORE, 인증 방식은 계정 로그인 유지
- API 키 방식에서 키 삭제 → 인증 방식을 계정 로그인으로 되돌림. 키가 없으면 API 키 방식 선택 거부
- 확인을 기다리는 명령은 async + `spawn_blocking`. 첫 확인이 끝나기 전 배지는 `AI: 확인 중`

테스트: `cargo test -p popeditor settings::` — 저장 → 새 Store 로 다시 읽기 동일(T2.2), DTO 직렬화에 표식 키 없음(T2.3)
