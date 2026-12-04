# app/src-tauri/src/ai — AI CLI 제공자 (인프라층)
역할: claude·codex·agy CLI 찾기·실행·상태 판별·키 정책. 제공자 추가(V3)·CLI 출력/옵션 변화 때 수정된다
설계: docs/nav-drafts/f2-ai-structure.md(구조안 A) · docs/design/ai-cli.md(C10 실측) · docs/design/baseline.md D3·D4 · spec F2·F6
공개 진입점(`mod.rs` 의 pub(crate)만): 기능 표 `PROVIDERS` · `Provider` 트레이트 · `StatusCache`(확인·캐시) · overview 계산 · keys(검증·끝 4자리·저장/삭제)

의존
- 들어오는 것: settings(F2), 이후 jobs(F5~F7)
- 나가는 것: platform(프로세스·kill_tree·자격 증명·알려진 폴더), redact(등록부), error, chrono
- 금지: storage·tauri 명령·`#[cfg]`(OS 분기는 platform 만)·HTTP 호출(CLI 실행만, 사용자 확정)

| 파일 | 역할 |
|---|---|
| mod.rs | 재수출 + `PROVIDERS`(id·표시 이름·명령·키 env·이미지 입력) |
| provider.rs | 트레이트(`spec`·`status_args`·`parse_status(out, now)` 순수)·Login·Plan·CliOutput |
| claude.rs · codex.rs · agy.rs | 상태 인자·순수 파서 (단계 4: 실행 인자·응답 분류) |
| discover.rs | PATH 다음 알려진 폴더 순서 탐색(폴더 목록은 인자) |
| exec.rs | 실행: stdin(없으면 null)·env 넣기/빼기·출력 수집·마감 초과 kill_tree |
| status.rs · overview.rs | 3행 병렬 확인(행당 10초)·메모리 캐시 / 기본 제공자·점 색·배지(순수) |
| keys.rs | 키 1~512·공백 불가·끝 4자리·저장소 경유·redact 등록 |

규칙
- 프롬프트는 stdin, 고정 인자만 argv. 키 원문은 argv·로그·DTO·파일 어디에도 두지 않는다(env 로만, API 키 방식일 때만)
- 계정 로그인 방식이면 그 제공자의 키 env 를 빼고 실행(상태 확인 포함, 사용자 확정). 권한 우회 플래그 금지. 작업 폴더는 임시 폴더
- 상태 판별: claude `auth status --json` / codex `login status` 종료 코드+문구 / agy `-p /model --output-format json` 종료 0 = 됨, 아니면 안 됨(단계 7 Windows 재판정). 판별은 종료 코드만으로 하지 않는다(문구 함께)
- 시계는 `now` 인자로(파서는 순수). 상태는 시작 때·다시 확인 때만 조회(baseline 캐시 예외 ①)
- 로그: target `ai`, `provider·step·exit·elapsed_ms·class` 한 줄

테스트: `cargo test -p popeditor ai::` — 실측 문구 고정본 파서, 가짜 CLI(platform `write_fake_cli`, 폴더 주입) 조합·무응답·argv 무키
