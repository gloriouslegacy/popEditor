# app/src-tauri/src/ai/auth — 로그인 (ai 하위)
역할: 로그인(CLI 로그인 프로세스·OpenRouter PKCE 키 교환)·루프백 수신. 로그인 흐름이 바뀔 때 수정된다. ChatGPT 앱 직접 로그인은 없음(F12 첫 줄, 2026-12-15 사용자 확정 — ChatGPT 요금제는 Codex CLI 로만)
설계: docs/design/connect.md V-4(키링)·V-6(루프백)·V-7(CLI 로그인) · 명세 F12(T12.4·T12.6·T12.15·T12.16)·F14(오류 params 키화·완료 페이지 두 언어) · 발주 분할 docs/nav-drafts/s55-structure.md §6 P16~P19 · 제거 기록 docs/nav-drafts/s55-chatgpt-removal.md
공개 진입점(settings 명령 경계와 ai 안에서만): `cli_login::Sessions`(start(conn, Login|Relogin, on_event)·code·cancel·cancel_all·url, Event Url/Finished/Failed/Expired/Cancelled) · `cli_logout::logout(conn, cancel)`(취소되면 E_CANCELLED) · `openrouter::login(cancel, open_url) -> Result<Event, AppError>`(settings `start_openrouter` 가 부름, 실패 카드 params `L_AI_LOGIN_OPEN_FAILED`·`L_AI_LOGIN_VERIFY_FAILED`) · `pkce`(Pkce·Secret·state·state_matches) · `loopback`(bind()·redirect_url·wait → Code|Fail)
의존
- 나가는 것: ai 의 `exec::base_command`(상속 env 정리 공유)·`discover`·`workdir`·`keys`(any_locked·load·save_login·KEY_EXAMPLE)·`links`(허용 주소)·`conn`(label_key) · ai/http 의 `auth_keys::exchange_openrouter` · platform(kill_tree·open_url·자격 증명) · redact · error(`text_in`·`Lang`) · popeditor_core::limits · base64(0.22, alloc만)·serde_json·rand
- 금지: tauri·storage·settings 참조, `#[cfg]`(OS 분기는 platform), 코드·state·verifier·키·로그인 주소를 로그·argv·오류 params·Debug·완료 페이지에(인가 주소는 open_url 로만), 0.0.0.0 묶기·고정 포트·HTTP 서버 크레이트, 권한 우회 플래그, 허용 목록 밖 주소를 화면에 넘기기, CLI 가 저장한 토큰·자격 증명 파일 읽기(Codex 사용량 조회 예외는 `ai/usage/` 만), 레포에 개인키·실제 토큰

| 파일 | 역할 |
|---|---|
| cli_plan.rs | CLI 대상 표(claude·codex, agy 없음): 고정 인자 ARGS·`Plan::find`·실행 명령 만들기·출력 줄 읽기(`read_lines`, 두 스트림이 바이트 예산 공유)·첫 허용 주소 찾기(`find_url`: 공백·제어 문자로 자르고 토큰의 첫 `https://` 부터 `links::resolve` 검사)·코드 형식 검사(1~`cliLoginCodeMaxChars`자·공백·제어 문자 없음, 오류 params example = `keys::KEY_EXAMPLE` + max 숫자)·연결 오류. `provider(conn)` = `conn::label_key` 로 `L_CONN_<ID>`(cli_logout·openrouter 도 씀) |
| cli_login.rs | 세션: 연결마다 하나(실행 중 두 번째 start 는 콜백 버림), 마감 `cliLoginDeadlineSecs` → kill_tree 후 Expired, 취소·cancel_all → kill_tree 후 wait. 코드는 stdin 락 밖에 쓰고 세션당 `cliLoginCodeMaxWrites` 회·누적 바이트 상한(넘으면 E_LOGIN). 읽기 스레드는 주소를 적기만, 워커가 락 밖에서 Url 을 보냄(늘 끝 이벤트보다 앞, 끝 뒤 없음, 최대 10ms 늦음). 끝난 세션 url() None. Event Debug 는 `Url(..)`. 워커 패닉 → Drop 가드 kill_tree |
| cli_logout.rs | 로그아웃 한 번: 고정 인자, `cliLogoutDeadlineSecs`, 취소 플래그(앱 종료) → kill_tree, 실패(마감·0 아닌 종료) → E_LOGIN + params `card: L_AI_LOGOUT_FAILED` |
| openrouter.rs | 키링 확인(잠김·읽기 실패 → E_KEYSTORE, 브라우저 안 엶) → pkce → `loopback::bind()` → 시작 전 취소면 Cancelled → 인가 주소(`https://openrouter.ai/auth?callback_url&code_challenge&S256&state`, expiration·limit 없음) open_url → wait(`cliLoginDeadlineSecs` 10분) → 교환 직전 키링 재확인 → 교환 → 받자마자 redact → `save_login`. Denied·취소 → Cancelled, 마감 → Expired, Bind → OPEN 카드, 콜백·교환 거절 → VERIFY 카드(E_LOGIN), Network → E_NETWORK, Busy → E_AI_BUSY. 테스트 주입은 private `login_with` |
| pkce.rs | verifier 32바이트·S256 challenge·state 16바이트(base64url 패딩 없음), `Secret` Debug 가림, `state_matches`(private `ct_eq` 상수 시간 비교). `as_str` 값은 요청 본문·주소에만 |
| loopback.rs | 콜백 수신기: `http://localhost:<포트>/callback` 하나. 127.0.0.1 임의 포트를 묶고 같은 포트 `[::1]` 도 묶음(AddrInUse 면 새 포트로 3회, 그래도 실패면 WARN 후 v4만). std TcpListener 비차단, 연결마다 작업 스레드(`thread::scope`, 동시 `MAX_CONNS` 16·넘으면 즉시 닫음, 결과는 채널·유휴 200ms recv_timeout), 읽기·쓰기 각 300ms·요청 머리 8KiB, 끝날 때 모두 join(패닉 → Io). 결과 Code \| Fail(Bind·Denied·Refused·NoCode·Io·Expired·Cancelled). 완료 페이지 `page()` = 카탈로그 `L_AUTH_DONE_PAGE` ko·en 두 문단(`<p lang>`)·`escape()`, 요청 값은 넣지 않음. 343줄 — 더하면 나눔 |
| cli_login_tests.rs · cli_session_tests.rs | 가짜 CLI(Linux sh, 다른 모듈 테스트용 `start_fake`) / 마감·취소·손자까지 0개·두 번째 start·코드 검사·쓰기 상한·로그아웃·주소 찾기(색·OSC 8·거부 예) (T12.4·T12.15) / 주소·이벤트 순서·콜백 재진입·끝난 뒤 url None. cli_login_tests 는 493줄 — 더하면 나눔 |
| pkce_tests.rs · loopback_tests.rs · openrouter_tests.rs | RFC 7636 예제·state 길이 / 실제 TCP 위조 콜백 9종·폭주 60개·상한 초과·헤더 4종·8KiB·취소·마감·포트 실패·IPv6·완료 페이지 두 언어·escape·한글 리터럴 0(T14.5, #35 공용 검사가 생기면 합침) / 가짜 교환·브라우저로 성공·거절 무시·실패 번역·카드·잠김 전후·취소·로그에 비밀 없음·auth 오류 params 한글 0·provider `L_CONN_`(T14.5) |

규칙
- 수치(마감·출력 `cliLoginOutputMaxBytes`·코드 길이·쓰기 횟수, 주소는 `linkUrlMaxBytes`)는 limits.json 이 원천. 루프백 8KiB·200ms·300ms·16 은 설계 값으로 코드 상수(메인 결정 2026-12-15)
- CLI 로그인 인자는 고정(claude `auth login`·`auth logout`, codex `login`·`logout`), agy 는 버튼 없음(F12). env 는 exec 와 같은 함수로 정리, 키 env 넣지 않음, cwd 는 임시 작업 폴더
- `on_event` 콜백은 세션 스레드에서 락 없이 불린다 — 안에서 `Sessions` 를 불러도 되고, 자기 세션 cancel 은 기다리지 않고 표시만 한다. 콜백에서 다른 연결을 cancel 하지 않는다(워커끼리 join 교착). 화면 전달은 비차단으로(settings 는 mpsc 로 넘김)
- 끝 이벤트(성공·실패·취소·마감)와 로그아웃 뒤 상태 재확인, 앱 전체에서 로그인·로그아웃 하나는 settings 의 `Logins` 몫(V-7)
- 루프백: state 없음·틀림·깨진 쿼리·경로 밖 → 404 후 계속 대기(2026-12-15 사용자 확정, OpenRouter 거절은 state 가 없어 취소·마감으로 끝남). state 맞을 때만 `access_denied` → 조용히, 그 밖 error·code 없음 → 저장 없이 E_LOGIN. 응답 no-store·CSP `default-src 'none'`·no-referrer·nosniff
- 한계(받아들임): 자식이 스스로 끝났을 때 손자 정리 없음 · 로그인 주소는 허용 호스트 첫 주소(P30 실측 뒤) · codex 호스트 `auth.openai.com` [추정, P30] · 로컬 악성 프로세스의 연결 폭주(초당 ~50개↑)는 로그인 실패 가능 · `[::1]` 묶기가 끝내 실패하면 v4 만 — 그때 다른 프로세스가 같은 포트 v6 를 쥐면 code 가 샐 수 있음(verifier 는 앱에만, 재시도 경로 테스트 없음) · 인가 주소의 state 는 브라우저 실행 인자로 보임 · 교환 직전 확인과 저장 사이 잠김은 OpenRouter 쪽 키만 남음 · accept 오류는 Io · `connections_over_the_limit_are_closed` 시간 의존
테스트: `cargo test -p popeditor ai::auth` — 가짜 CLI·가짜 서버만. 실제 로그인은 P30 에서 사용자 승인 때만
