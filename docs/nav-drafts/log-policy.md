# 실패 로그 레벨·중복 — ADR 초안 + 구현 분할안

상태: **승인**(2026-12-05 사용자 확정 — 초안 그대로, Q1 (a)·Q2 (a)·Q3 (a)). baseline D6-1 에 반영됨. 들어갈 곳: `docs/design/baseline.md` D6 "키 가림" 줄 다음 새 절 `### D6-1 실패 로그 레벨·중복`.
근거: `docs/archive/review-2026-12-05-logging.md`(결함 9건) · baseline D6 L82-L84 · 코드 실측(아래 `[실측]` 은 2026-12-05 HEAD 519442a 기준).

## 0. 확정 입력 (2026-12-05 사용자 확정 — 되돌리지 않음)
- ① 실패는 **한 번**, 레벨은 의미대로: 사람 조치 ERROR · 자동 복구 WARN · 사용자 입력 거부 **INFO**.
- ② 수정: **AppError 에 원인 칸을 추가**. 번역 지점은 로그 없이 원인을 실어 올리고, 종단(presets `Call::finish`·settings `finish`·fonts 종단·ai `run finished`)이 원인과 함께 의미 레벨로 한 번 남긴다.
- ③ 어떤 실패도 DEBUG 로만 남기지 않는다. **명시 예외**: 검증 전용 명령(`presets_validate` 등)이 돌려주는 거부 목록은 실패가 아닌 정상 결과 → DEBUG 유지.
- ④ 락 포이즌은 `PoisonError::into_inner` 복구, 스레드 join 패닉은 오류로 번역.
- ⑤ 화면: 백엔드 밖 오류 로그와 "AppError 아니면 E_IPC" 변환은 `ipc` 한 곳. `console.*` 금지 — eslint `no-console`(테스트 제외)·`no-empty`.

## 1. 결정 (baseline 에 들어갈 본문)

### 1-1 원인 칸 — 지금 도입
- 모양: `cause: Option<String>`(private 칸). 생성은 `AppError::new(..)` 그대로 + `.with_cause(impl Display) -> Self`(512자에서 문자 경계로 자름, 이미 있으면 덮어씀 — 다시 번역할 때는 `with_cause(e.for_log())`). 읽기 `cause() -> Option<&str>`.
- 내용: 지금 번역 자리 로그에 찍던 필드 그대로(`kind={:?} err={e}`, OS 코드, 상대 경로, 사유 문자열). 키 원문·CLI 출력 원문·사용자 프롬프트는 넣지 않는다(ai `extract_payload` 사유는 `&'static str` 라 안전 [실측 ai/claude.rs:58]).
- **화면으로 직렬화하지 않는다.** 수동 `Serialize` 는 `{code,message,params}` 3칸 그대로 [실측 error.rs:101-110]. `Display`(`CODE: 문구`)에도 넣지 않는다(Display 는 boot abort·종단 `err=` 에 쓰임). → 공개 계약(IPC 응답) 불변, **되돌리기 쉬움**.
- ts-rs 영향 없음: AppError 는 ts-rs 생성물이 아니고 TS 쪽은 손으로 쓴 `ipc/invoke.ts` 의 `AppError` [실측 error.rs 에 ts-rs derive 없음, invoke.ts:5].
- 가림: 로그 포맷터가 줄 전체를 `redact` 에 통과시키므로 [실측 logging.rs:53-64] 원인 칸에 별도 가림은 두지 않는다. 화면으로 안 나가므로 "params 는 만드는 모듈이 redact" 규칙의 대상도 아니다.
- `PartialEq` 는 수동 구현으로 **code+params 만 비교**(원인은 진단값, 정체성 아님). 이유: `errors.contains(&e)`(presets/mod.rs:231)·`assert_eq!(err, AppError::new(..))`(fonts/store.rs:461 등) 기존 비교가 원인 추가로 깨지지 않게.
- 포기하는 것: 원인이 문자열이라 `io::ErrorKind` 같은 구조 정보로 분기할 수 없다(분기는 번역 지점에서 이미 끝남). 테스트에서 원인은 `==` 가 아니라 `cause()` 로 확인해야 한다.

### 1-2 종단의 레벨 고르기 — 코드 기본값 + `.fault()` 한 개
- AppError 에 private `severity`(`Rejected` → INFO · `Fault` → ERROR). 기본값은 `error_codes!` 표에 칸 하나를 더해 코드마다 정한다(새 코드 추가 때 빠뜨리면 컴파일 오류).
  - Rejected(INFO): FileType·FileSize·FileBroken·ReadOnly·Required·Range·TooMany·Format·DupName·Token·Filename·Cancelled
  - Fault(ERROR): DataDir·Save·UpdateVerify·UpdateDownload·Keystore·Ipc·NoProvider·CliMissing·Login·Limit·BadResponse·Timeout·Key·Cli
- 같은 코드가 의미상 사람 조치일 때만 번역 지점이 `.fault()` 를 붙인다. 예: 자기 저장 파일 손상 `presets/store.rs` `read`·`all`(폴더 못 읽음)의 E_FILE_BROKEN → ERROR, 업로드 손상(fonts·logos)은 기본 INFO.
- `level() -> log::Level`(Info|Error), `for_log() -> impl Display` = `err="<CODE: 문구>" cause="<원인|->"`. 종단은 성공은 지금 레벨, 실패는 `log::log!(target, e.level(), "{op} result=rejected {ctx} {} ms={ms}", e.for_log())` 한 줄.
- AppError 에는 WARN 이 없다: 화면으로 돌려준 실패는 복구된 것이 아니다. WARN 은 1-3 의 자리 로그(복구 경로)와 ai 재시도 표시에만 쓴다.
- 대안 비교: (가) 코드 표만 — E_FILE_BROKEN 이 두 뜻이라 안 됨. (나) 모든 생성자에 레벨 인자 — 호출 자리 수십 곳을 다 고쳐야 함. (다) "원인 있으면 ERROR" 규칙 — 업로드 손상도 원인이 있어 틀림. → 표 기본값 + 예외 한 메서드가 가장 적게 고친다.
- 포기하는 것: `.fault()` 를 잊으면 INFO 로 낮게 남는다. 막는 수단 = 해당 발주 완료 기준에 "`ErrorCode::FileBroken`·`Format` 생성 자리 전수 판정" + 테스트 `level()` 단언.

### 1-3 원인을 싣지 않고 자리에서 남기는 예외 (오류를 반환하지 않는 경로)
규칙: **오류를 반환하지 않는 곳**만 자리에서 로그한다. 손에 AppError 가 있으면 `e.for_log()` 로 원인을 함께.
- (a) 기본값·빈 목록으로 복구 → WARN: settings/store.rs:52·62·104·108, fonts/store.rs:207·232·271·284·296, presets/store.rs:92(손상 파일 건너뜀), settings `shown_last4`(commands.rs:231), ai `keys::register_all`(지금은 load 의 WARN 에 기댐 → 직접 WARN), ai status 행 확인 실패·작업 폴더 실패(status.rs:128·142).
- (b) 주 결과는 성공, 부수 정리 실패 → WARN: fonts/store.rs:245·252, presets/logos.rs:74·225, ai/exec.rs:226, storage/assets.rs:63(경합, 기존 키 유지).
- (c) 반환할 곳이 없는 최상위 → ERROR: boot abort lib.rs:97, 스모크 표식 쓰기 smoke.rs:212.
- (d) 백그라운드 확인 실패 → WARN: update check(update.rs:68, 작업 계속 R4·다음 실행에 다시 확인).
- (e) 원인을 실을 수 없는 번역: `storage::read_asset` → `StatusCode`(assets.rs:149 WARN 유지). popasset 종단(lib.rs:149)은 상태 코드만.
- DEBUG 추적 줄(성공·프로세스 경과 `cli finished` 등)은 실패 기록이 아니므로 허용. 단 실패의 **유일한** 기록이면 안 된다(③).

### 1-4 AI 실행 — 종단 위치와 도입 조건
- 지금(jobs 가 `ai::run` 을 아직 안 부름 [실측 jobs/ 에 호출 없음]): `run finished` 가 종단. 모든 경로(모르는 제공자 포함) 한 줄, 레벨 = `RunError::level()`: Cancelled INFO, 그 밖 ERROR(결정 필요 Q2). 원인 = 내부 `why`(봉투 사유·io 단계·OS 코드·키 저장소 원인).
- `RunError` 에 `why: Option<String>` 을 둔다(F5 에서 jobs 가 종단이 될 때 쓰려고 — 확정된 다음 단계 요구사항).
- 도입 조건 F5(jobs 가 `ai::run` 호출): 종단을 jobs 명령으로 옮기고 `run finished` 는 DEBUG 추적으로 내린다. 자동 재시도(E_BAD_RESPONSE 1회, D4)의 첫 실패는 jobs 가 WARN "retrying", 포기·비대상 실패는 ERROR 한 줄. 시도 실패와 작업 실패를 두 번 ERROR 로 남기지 않는다.
- `exec`·`status` 는 번역 지점: exec.rs:247·254·260 은 DEBUG 추적으로, 기록은 run/status 종단이.

### 1-5 화면(TS)
- `ipc` 가 `toAppError(e, cmd)`(AppError 아니면 E_IPC, 원래 값은 cause) 와 `log.{error,warn,info}(msg)`(plugin-log, 실패는 삼킴)를 내보낸다. features·shell 은 이것만 쓴다.
- `call()` 의 JS 로그: 백엔드 형태 오류는 백엔드 종단이 이미 남겼으므로 다시 남기지 않고, E_IPC(백엔드 밖 reject)만 ERROR(결정 필요 Q1 — baseline D6 L83 "화면 오류는 ipc 래퍼가 JS 로그로" 문장을 이렇게 고침).
- invoke 전 사전 입력 거부(ipc/presets.ts:40·fonts.ts:21)는 INFO 한 줄(결정 필요 Q3).
- `ui/messages.ts:15` DEV 전용 `console.warn` 은 ui 가 ipc 를 import 할 수 없어(ui/CLAUDE.md 금지) 줄 단위 `eslint-disable-next-line no-console -- DEV 전용` 으로 남긴다.

### 1-6 error 모듈 의존·줄 수
- "의존 없음" = 크레이트 안 모듈을 import 하지 않음. 바깥 크레이트는 serde·serde_json + **log(새로, `log::Level` 반환용)**. baseline D6 문장에 이 뜻을 적는다. log 를 피하려면 `level()` 대신 `Severity` 를 공개하고 종단마다 match — 종단 3곳 중복이라 권장 안 함.
- 줄 수: error.rs 223줄 [실측] → 약 275~300줄 [추정](칸·메서드 ~35, 테스트 ~40). 350 안. presets/mod.rs 는 349줄 [실측] — E2 는 Err 분기·parse 로그 제거로 **줄어드는** 변경만 허용.

## 2. 대안 (기각, 기록용)
- **대안 B — 원인 칸 없음(보고서 원안 ②)**: 원인을 버리는 번역 자리가 의미 레벨로 남기고 종단은 결과 코드만 성공 레벨. 얻는 것: 타입 변경 0. 잃는 것: 한 실패가 두 줄로 갈리고(원인 줄·결과 줄), 레벨 판단이 번역 지점 수십 곳에 흩어짐. 사용자가 ②를 수정해 기각.
- **대안 C — `source: Option<Arc<dyn Error + Send + Sync>>`**: 원인 연쇄·구조 보존. 잃는 것: `Eq` derive 불가·수동 Clone/PartialEq/Debug, io::Error Display 에 맥락(상대 경로·단계)이 없어 결국 문자열 맥락이 또 필요. 두 번째 소비자(원인 종류로 분기하는 코드)가 생기면 재검토.

## 3. 보고서 결함 9건 → 이 ADR 아래 수정
| # | 결함 | 수정 | 발주 |
|---|---|---|---|
| 1 | presets `Call::finish` Err 를 호출 레벨로 | Err 는 `e.level()`+`for_log()`. store·logos·parse 의 자리 로그는 원인으로. 자기 파일 손상 `.fault()` ERROR, 입력 거부 INFO, validate 거부 목록은 Ok DEBUG(예외) | E2 |
| 2 | E_BAD_RESPONSE 가 WARN 이상 어디에도 없음 | `run finished` 가 ERROR + why=봉투 사유(run.rs:227 DEBUG 는 why 로) | E5 |
| 3 | fonts·settings 실패를 INFO `rejected` | 종단 `e.level()`. fonts check.rs:48·53 DEBUG·store.rs:224, settings store.rs:122·mod.rs:93·commands.rs:138, keys.rs:114 → 원인 | E3·E4 |
| 4 | `run finished` 실패도 INFO, exec.rs:247 | 1-4 레벨 표. exec 은 DEBUG 추적, 기록은 종단 | E5·E6 |
| 5 | popasset 503 DEBUG(lib.rs:140) | 상태 5xx 면 WARN, 그 밖 DEBUG | E8 |
| 6 | 포이즌 `expect`·join `expect` | smoke.rs:202·update.rs:41 `into_inner`, exec.rs:235 `io::Error::other` → Failed(E_CLI, 원인 있음) | E8·E6 |
| 7 | 화면 `console.*` 3곳 | `ipc.log.*` 로, eslint `no-console` 으로 고정 | T2·T3 |
| 8 | E_IPC 변환 두 벌 | 실측 **세 벌**(UpdateBar.tsx:21 추가) → `ipc.toAppError` 하나 | T1·T2 |
| 9 | PresetForm `presets_get null` 앱 로그 없음 | `ipc.log.error` 한 줄 후 화면 오류 | T2 |
| 참고 | messages.ko.json:28 명령 이름 노출 | 의도로 유지(이 ADR 범위 밖) | — |

## 4. 구현 발주 분할 (1건 = 완료 기준 1개, 파일 5개 이하)
| 발주 | 파일 | 완료 기준 | 테스트 | 선행 |
|---|---|---|---|---|
| E1 error | `src-tauri/src/error.rs` | 1-1·1-2 의 칸·메서드·표 칸·수동 PartialEq. 직렬화 3칸 불변, 기존 호출 자리 무변경으로 컴파일 | `cargo test -p popeditor error::` — 원인 미직렬화·Display 불변·코드별 기본 레벨·`.fault()`·512자 자름·PartialEq 원인 무시 | — |
| E2 presets | `presets/mod.rs`·`store.rs`·`logos.rs`(필요 시 `input.rs`) | 반환하는 실패 자리에 WARN/ERROR 로그 0, 원인 실음, 종단 한 줄 의미 레벨. read·all `.fault()`. mod.rs ≤349줄 | `cargo test -p popeditor presets` + 손상 파일 get → `level()==Error`·`cause().is_some()`, 형식 밖 입력 → Info | E1 |
| E3 fonts | `fonts/mod.rs`·`check.rs`·`store.rs` | 같은 기준. `upload_args` 거부도 종단 한 줄로 합침(mod.rs:101 제거) | `cargo test -p popeditor fonts` + 손상 업로드 Info+원인, index 쓰기 실패 Error+원인 | E1 |
| E4 settings·keys | `settings/commands.rs`·`mod.rs`·`store.rs`·`ai/keys.rs`·`settings/commands_tests.rs` | 같은 기준. keys 는 로그 대신 원인, `shown_last4`·`register_all` 은 1-3(a) WARN+원인 | `cargo test -p popeditor settings::` `ai::keys` + 쓰기 실패 Error+원인 | E1 |
| E5 ai run | `ai/run.rs`·`ai/run_tests.rs` | 모든 경로 `run finished` 한 줄, `RunError::level()`·`why`, run.rs:133·195·227·236 자리 로그 제거 | `cargo test -p popeditor ai::run` — 원인 7종 레벨 표·why 있음 | E1 |
| E6 ai exec·status | `ai/exec.rs`·`ai/status.rs`·`ai/exec_tests.rs` | exec 실패 기록 줄 DEBUG, join 패닉 → Failed, status 행 확인 실패 WARN+사유 | `cargo test -p popeditor ai::` | E5 |
| E7 storage | `storage/assets.rs`·`id.rs`·`tmp.rs` | put_asset·new_id·fresh·clear_tmp·copy_asset 로그 대신 원인(assets.rs:51 `.fault()`), 1-3(b)(e) 유지 | `cargo test -p popeditor storage` + 원인 단언 | E2·E3 |
| E8 boot·smoke·update | `lib.rs`·`smoke.rs`·`update.rs` | 결함 5·6, update install 실패 ERROR(update.rs:95), check WARN 유지 | 전체 `cargo test --workspace`·clippy | E1 |
| T1 ipc | `src/ipc/invoke.ts`·`index.ts`·`presets.ts`·`fonts.ts`·`ipc.test.ts` | `toAppError`·`log` 내보냄, `call()` 은 E_IPC 만 ERROR(Q1), 사전 거부 INFO(Q3) | `npm test -- ipc`(로그 호출 모의 단언) | E2·E3·E4 |
| T2 화면 | `features/presets/PresetsScreen.tsx`·`FontList.tsx`·`PresetForm.tsx`·`features/settings/aiStore.ts`·`shell/UpdateBar.tsx` | `console.*`·자체 E_IPC 변환 0 | `npm test`·`npm run typecheck` | T1 |
| T3 lint | `eslint.config.js`·`src/ui/messages.ts` | `no-console`(테스트 제외)·`no-empty` 켜고 `npm run lint` 통과 | `npm run lint` | T2 |

병렬: E1 뒤 E2·E3·E4·E5·E8 동시 가능(파일 겹침 없음). 마무리 공통 검사 = `cargo fmt --all --check`·clippy·`npm run lint`.
메인 몫(코드 아님): baseline D6 L83 문장 수정 + D6-1 절, 안내 파일 갱신 — `src/ipc/CLAUDE.md`(로그 규칙), `app/src-tauri/CLAUDE.md`(로그 줄), presets·fonts·settings·ai CLAUDE.md(원인 칸·종단 레벨), `ai/keys.rs`·`run.rs` 의 "load 가 WARN 으로 남김" 주석은 E4·E5 가 고침.

## 5. 결정 필요 (사용자)
- Q1 ipc `call()` 이 백엔드 형태 오류도 JS 로그로 다시 남길까? 권장 **(a) 남기지 않음, E_IPC 만 ERROR**. (b) 지금처럼 모두 ERROR(중복·입력 거부도 ERROR) (c) 백엔드 오류는 DEBUG 추적만.
- Q2 AI 환경 상태 실패(E_LOGIN·E_KEY·E_CLI_MISSING·E_LIMIT)의 레벨? 권장 **(a) ERROR(사람 조치 원칙 그대로)**. (b) WARN(자주 나는 환경 상태로 봄) (c) E_LIMIT 만 WARN.
- Q3 invoke 전 화면 사전 입력 거부 기록? 권장 **(a) INFO 한 줄(확정 원칙 "입력 거부 INFO")**. (b) 로그 안 함 문서화(보고서 안).

## 6. open issues
- projects(store.rs 로그 12곳)·assets·jobs 는 명령이 아직 없다 [실측 lib.rs 에 등록 없음] → 도입 조건: 그 모듈 명령 발주 때 이 절을 따른다. E7 이후 projects 의 copy_asset 실패는 종단이 생길 때까지 기록 없음(지금 도달 경로 없음 [추정]).
- 로그 캡처 테스트 장치가 없어 "한 번만" 은 `level()`·`cause()` 단언 + reviewer 의 `log::(warn|error)!` 근처 `AppError::new` 수동 점검으로 확인 [추정: 캡처 장치 새로 만들 가치 낮음].
- `no-floating-promises`(타입 정보 린트) 는 보류 — 보고서대로 비용 보고 별도 결정.
- `plugin-log` 실제 출력 대상·Windows 빌드본 로그 파일은 단계 7 실측 [모름].
