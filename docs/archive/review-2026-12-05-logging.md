# 로그·예외 정책 점검 (2026-12-05, Claude Orchestration 레포 세션에서 reviewer 2건 감사)

범위: `app/src-tauri` `.rs` 74개(15,509줄) · `app/src` `.ts/.tsx` 35개. 판정만, 코드 수정 없음. 기준: `docs/design/baseline.md` L77-L84 · `docs/spec/popeditor.md` L10 · 일반 로그·예외 규칙.
결과: 높음 0 · 중간 1 · 낮음 8. 형식·키 가림·원자적 쓰기·타임아웃·`ipc` 단일 경로는 준수.

## 이 프로젝트 세션에서 할 일 (권장 순서)
1. `baseline.md` 에 새 절 "실패 로그 레벨·중복" 을 먼저 적는다(ADR, 사용자 확인). 권장 원칙:
   - (패키지 v0.32.0 초안 원칙과 맞춤) 실패는 **한 번**, 레벨은 의미대로 — 사람 조치 ERROR · 자동 복구 WARN · 사용자 입력 거부 INFO 또는 WARN(하나로 정함). 기본 자리는 종단.
   - 번역 지점은 로그 없이 원인을 실어 올린다. **원인을 버리는 번역**(E_ 코드로 바꾸며 `map_err(|_|…)`)만 그 자리에서 원인을 위 레벨로 남기고, 그 실패의 종단 로그(`Call::finish`·`settings::finish`·`run finished` 류)는 결과 코드만 성공과 같은 레벨. 원인이 실려 올라온 실패는 종단이 원인과 함께 위 레벨로.
   - 어떤 실패도 DEBUG 로만 남기지 않는다 — 버린 자리나 종단 중 한 곳은 WARN 이상(입력 거부는 정한 레벨).
   - 락 포이즌은 `PoisonError::into_inner` 로 복구(크레이트 안 한 방식), 스레드 join 패닉은 오류로 번역.
   - 화면: 백엔드 밖 오류도 `ipc` 의 로그 헬퍼 한 곳으로(`console.*` 금지), "AppError 아니면 E_IPC" 변환도 `ipc` 한 곳.
2. 구현 발주 2건(Rust · TS)으로 아래 표를 한 번에 고친다. eslint 에 `no-console`(테스트 제외)·`no-empty` 추가, `no-floating-promises` 는 타입 정보 린트 비용을 보고 결정.

## 결함 표
| 심각도 | 내용 | 위치 |
|---|---|---|
| 중간→낮음 | `Call::finish` 가 `Err` 여도 호출 레벨(DEBUG/INFO)로 `result=rejected`. 하위 store 가 WARN/ERROR 를 남기는 경로(E_FILE_BROKEN)는 store 가 원인을 버리는 번역이면 위 원칙에 맞고, 원인을 실어 올리면 종단이 원인과 함께 남겨야 함(먼저 확인). 또 하위가 로그하지 않는 실패(입력 검증 거부 등)가 DEBUG 로만 남지 않는지 확인 | `src-tauri/src/presets/mod.rs:190-193`(호출 :96·:111·:131·:141·:149) |
| 중간 | E_BAD_RESPONSE 는 하위 DEBUG + 종단 `run finished` INFO 뿐 — 실패가 WARN 이상 어디에도 없음(원칙 ③) | `ai/exec.rs`·`ai/run.rs` `run finished` |
| 낮음 | 같은 패턴: 실패를 INFO `rejected` 로(하위가 ERROR/WARN 이미 남김) | `fonts/mod.rs:109·129`, `settings/commands.rs` `finish` Err 분기 |
| 낮음 | `run finished` 가 실패(E_TIMEOUT·E_CLI·E_BAD_RESPONSE)도 INFO, E_BAD_RESPONSE 는 하위도 DEBUG 뿐 | `ai/run.rs` `run finished`, `ai/exec.rs:247` |
| 낮음 | `DataDir` 상태 없음 503 이 DEBUG 만 | `lib.rs:140` |
| 낮음 | 락 포이즌 `expect`(다른 곳은 `into_inner` 복구), 리더 스레드 `join().expect` | `smoke.rs:202`, `update.rs:41`, `ai/exec.rs:235` |
| 낮음 | 화면 `console.error`/`warn` — 앱 로그 파일에 안 남음(2곳은 "메인 결정" 주석) | `features/presets/PresetsScreen.tsx:30`, `features/settings/aiStore.ts:32`, `features/presets/FontList.tsx:40` |
| 낮음 | "AppError 아니면 E_IPC" 변환 두 벌 | `PresetsScreen.tsx:28-32` ↔ `aiStore.ts:30-34` |
| 낮음 | 화면 메시지만 있고 앱 로그 없음(`presets_get null` 이상 상태) | `features/presets/PresetForm.tsx:31` (`ipc/presets.ts:40`·`ipc/fonts.ts:21` 입력 거부는 "로그 안 함" 문서화로 충분) |
| 참고 | 내부 오류 문구에 명령 이름 노출 — 의도면 유지 | `shared/messages.ko.json:28` |

## 확인 못 한 범위
`cargo test`·`clippy`·`npm test` 미실행 · `jobs/`·`ai/provider.rs`·`windows*.rs` 는 구조 수준만 · TS 11개 파일은 grep 만 · `plugin-log` 실제 출력 대상(파일·stdout)과 Windows 빌드본 로그 파일 생성은 미확인(단계 7 실측 때).
