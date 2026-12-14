# app/src-tauri/src/ai/auth — 로그인·토큰 (ai 하위)
역할: 로그인(CLI 로그인 프로세스·ChatGPT OAuth·OpenRouter PKCE 키 교환)·루프백 수신·토큰 수명. 로그인 흐름·토큰 규칙이 바뀔 때 수정된다
설계: docs/design/connect.md V-4(키링)·V-6(루프백)·V-7(CLI 로그인) · 명세 F12(T12.4~T12.6·T12.15·T12.16) · 발주 분할 docs/nav-drafts/s55-structure.md §6 P16~P22
공개 진입점(ai 안에서만, 단계별로 생김): `cli_login::Sessions`(start(conn, Login|Relogin, on_event)·code·cancel·cancel_all·url, Event Url/Finished/Failed/Expired/Cancelled) · `cli_logout::logout` · `loopback`·`pkce`(P18) · `openrouter::login`(P19) · `chatgpt::login`·`jwt`(P20) · `tokens::access`(P21) · 세션 묶음 boot manage·명령 경계 settings(P17). 호출부가 생기기 전까지 mod.rs 에 `expect(dead_code)`(P17 이 지움)
의존
- 나가는 것: ai 의 `exec::base_command`(상속 env 정리 공유)·`discover`·`workdir`·`keys`·`links`(허용 주소)·`conn` · platform(kill_tree·open_url·자격 증명) · redact · error · popeditor_core::limits · ai/http 의 `client`(교환·갱신·폐기 HTTPS)
- 금지: tauri·storage·settings 참조, `#[cfg]`(OS 분기는 platform), 토큰·코드·키·로그인 주소를 로그·argv·오류 params 에, 0.0.0.0 묶기·고정 포트, 권한 우회 플래그, 허용 목록 밖 주소를 화면에 넘기기, CLI 가 저장한 토큰·자격 증명 파일 읽기(약관)

| 파일 | 역할 |
|---|---|
| cli_plan.rs | CLI 대상 표(claude·codex, agy 없음): 고정 인자 ARGS·`Plan::find`·실행 명령 만들기·출력 줄 읽기(`read_lines`, 두 스트림이 바이트 예산 공유)·첫 허용 주소 찾기(`find_url`: 공백·제어 문자로 자르고 토큰의 첫 `https://` 부터 `links::resolve` 검사)·코드 형식 검사(1~`cliLoginCodeMaxChars`자·공백·제어 문자 없음)·연결 오류 |
| cli_login.rs | 세션: 연결마다 하나(실행 중 두 번째 start 는 콜백 버림), 마감 `cliLoginDeadlineSecs` → kill_tree 후 Expired, 취소·cancel_all → kill_tree 후 wait. 코드는 stdin 락 밖에 쓰고 세션당 `cliLoginCodeMaxWrites` 회·누적 바이트 상한(넘으면 E_LOGIN). 읽기 스레드는 주소를 적기만, 워커가 락 밖에서 Url 을 보냄(늘 끝 이벤트보다 앞, 끝 뒤 없음, 최대 10ms 늦음). 끝난 세션 url() None. Event Debug 는 `Url(..)`. 워커 패닉 → Drop 가드 kill_tree |
| cli_logout.rs | 로그아웃 한 번: 고정 인자, `cliLogoutDeadlineSecs`, 실패(마감·0 아닌 종료) → E_LOGIN + params `card: L_AI_LOGOUT_FAILED` |
| cli_login_tests.rs · cli_session_tests.rs | 가짜 CLI(Linux sh) / 마감·취소·손자까지 0개·두 번째 start·코드 검사·쓰기 상한·로그아웃·주소 찾기(색·OSC 8·거부 예) (T12.4·T12.15) / 주소·이벤트 순서·콜백 재진입·끝난 뒤 url None |

규칙
- 수치(마감·출력 `cliLoginOutputMaxBytes`·코드 길이·쓰기 횟수, 주소는 `linkUrlMaxBytes`)는 limits.json 이 원천
- CLI 로그인 인자는 고정(claude `auth login`·`auth logout`, codex `login`·`logout`), agy 는 버튼 없음(F12). env 는 exec 와 같은 함수로 정리, 키 env 넣지 않음, cwd 는 임시 작업 폴더
- `on_event` 콜백은 세션 스레드에서 락 없이 불린다 — 안에서 `Sessions` 를 불러도 되고, 자기 세션 cancel 은 기다리지 않고 표시만 한다. 콜백에서 다른 연결을 cancel 하지 않는다(워커끼리 join 교착). 화면 전달은 비차단으로
- 끝 이벤트(성공·실패·취소·마감)와 로그아웃 뒤에는 늘 캐시를 건너뛴 상태 재확인, 로그인은 앱 전체에서 동시에 하나(V-7, P17 이 명령 경계에서)
- 한계(받아들임): 자식이 스스로 끝났을 때 손자 정리 없음 · 로그인 주소는 허용 호스트 첫 주소(경로 접두·뒤에 붙은 문장 부호는 P30 실측 뒤) · codex 호스트 `auth.openai.com` 은 [추정, P30] · 콜백 안 cancel 직후 앱 종료면 그 워커는 join 안 됨(P17 에서 확인)
- 루프백: 127.0.0.1(·::1)·임의 포트, 요청 줄·헤더 8KiB, 지정 경로 밖은 404 후 계속 대기, state 불일치·code 없음 → 저장 없이 E_LOGIN, `access_denied` → 조용히 `로그인 필요`
- 갱신 토큰은 받은 즉시 키링 교체 후 메모리 갱신, 갱신은 한 번에 하나. 늦은 응답·동시 401 규칙은 V-4. 접근·ID 토큰은 메모리에만
테스트: `cargo test -p popeditor ai::auth` — 가짜 CLI·가짜 서버만. 실제 로그인은 P30 에서 사용자 승인 때만
