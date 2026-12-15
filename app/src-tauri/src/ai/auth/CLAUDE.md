# app/src-tauri/src/ai/auth — 로그인·토큰 (ai 하위)
역할: 로그인(CLI 로그인 프로세스·ChatGPT OAuth·OpenRouter PKCE 키 교환)·루프백 수신·ID 토큰 검증·토큰 수명. 로그인 흐름·토큰 규칙이 바뀔 때 수정된다
설계: docs/design/connect.md V-4(키링)·V-6(루프백·ID 토큰)·V-7(CLI 로그인) · 명세 F12(T12.4~T12.6·T12.15·T12.16) · 발주 분할 docs/nav-drafts/s55-structure.md §6 P16~P22 · 사실 docs/nav-drafts/s55-terms.md(OpenAI discovery)
공개 진입점(settings 명령 경계와 ai 안에서만): `cli_login::Sessions`(start(conn, Login|Relogin, on_event)·code·cancel·cancel_all·url, Event Url/Finished/Failed/Expired/Cancelled) · `cli_logout::logout(conn, cancel)`(취소되면 E_CANCELLED) · `openrouter::login(cancel, open_url) -> Result<Event, AppError>`(settings `start_openrouter` 가 부름, 실패 카드 params `L_AI_LOGIN_OPEN_FAILED`·`L_AI_LOGIN_VERIFY_FAILED`) · `jwt`(Jwks::parse·verify_id_token·Expect·Claims·JwtFail) · `pkce`(Pkce·Secret·state_matches·ct_eq)·`loopback`(bind(Shape)·redirect_url·wait → Code|Fail) · 이후 `chatgpt::login`(P20) · `tokens::access`(P21)
의존
- 나가는 것: ai 의 `exec::base_command`(상속 env 정리 공유)·`discover`·`workdir`·`keys`(any_locked·load·save_login)·`links`(허용 주소)·`conn` · ai/http 의 `auth_keys::exchange_openrouter` · platform(kill_tree·open_url·자격 증명) · redact · error · popeditor_core::limits · base64(0.22, alloc만)·ring(0.17, alloc만 — RSA 서명 검증)·serde_json·rand
- 금지: tauri·storage·settings 참조, `#[cfg]`(OS 분기는 platform), 토큰·코드·state·nonce·verifier·키·로그인 주소를 로그·argv·오류 params·Debug 에(인가 주소는 open_url 로만), 0.0.0.0 묶기·고정 포트·HTTP 서버 크레이트·JWT 크레이트, 권한 우회 플래그, 허용 목록 밖 주소를 화면에 넘기기, CLI 가 저장한 토큰·자격 증명 파일 읽기(Codex 사용량 조회 예외는 `ai/usage/` 만), 레포에 개인키·실제 토큰

| 파일 | 역할 |
|---|---|
| cli_plan.rs | CLI 대상 표(claude·codex, agy 없음): 고정 인자 ARGS·`Plan::find`·실행 명령 만들기·출력 줄 읽기(`read_lines`, 두 스트림이 바이트 예산 공유)·첫 허용 주소 찾기(`find_url`: 공백·제어 문자로 자르고 토큰의 첫 `https://` 부터 `links::resolve` 검사)·코드 형식 검사(1~`cliLoginCodeMaxChars`자·공백·제어 문자 없음)·연결 오류 |
| cli_login.rs | 세션: 연결마다 하나(실행 중 두 번째 start 는 콜백 버림), 마감 `cliLoginDeadlineSecs` → kill_tree 후 Expired, 취소·cancel_all → kill_tree 후 wait. 코드는 stdin 락 밖에 쓰고 세션당 `cliLoginCodeMaxWrites` 회·누적 바이트 상한(넘으면 E_LOGIN). 읽기 스레드는 주소를 적기만, 워커가 락 밖에서 Url 을 보냄(늘 끝 이벤트보다 앞, 끝 뒤 없음, 최대 10ms 늦음). 끝난 세션 url() None. Event Debug 는 `Url(..)`. 워커 패닉 → Drop 가드 kill_tree |
| cli_logout.rs | 로그아웃 한 번: 고정 인자, `cliLogoutDeadlineSecs`, 취소 플래그(앱 종료) → kill_tree, 실패(마감·0 아닌 종료) → E_LOGIN + params `card: L_AI_LOGOUT_FAILED` |
| openrouter.rs | 키링 확인(잠김·읽기 실패 → E_KEYSTORE, 브라우저 안 엶) → pkce → loopback bind → 시작 전 취소면 Cancelled → 인가 주소(`https://openrouter.ai/auth?callback_url&code_challenge&S256&state`, expiration·limit 없음) open_url → wait(`cliLoginDeadlineSecs` 10분) → 교환 직전 키링 재확인 → 교환 → 받자마자 redact → `save_login`. Denied·취소 → Cancelled, 마감 → Expired, Bind → OPEN 카드, 콜백·교환 거절 → VERIFY 카드(E_LOGIN), Network → E_NETWORK, Busy → E_AI_BUSY. 테스트 주입은 private `login_with` |
| jwt.rs | 순수 ID 토큰 검증: 빈 기대값 거부 → 크기(`idTokenMaxBytes`) → 조각 3개(base64url 엄격) → alg 정확히 RS256 → crit 거부 → kid 필수·JWKS 에 있음 → ring RSA_PKCS1_2048_8192_SHA256 → iss 정확히 → aud(문자열 같음 / 배열 포함, 2개 이상이면 azp = client id) → exp+60초 > now → nonce `ct_eq`. Jwks 는 `jwksMaxBytes`·`jwksMaxKeys`, RSA·sig·RS256 키만, kid 중복 거부. nbf·iat 안 봄. Claims(sub·email) Debug 가림 |
| pkce.rs | verifier 32바이트·S256 challenge·state/nonce 16바이트(base64url 패딩 없음), `Secret` Debug 가림, `ct_eq`(상수 시간, state·nonce 공용)·`state_matches`. `as_str` 값은 요청 본문·주소에만 |
| loopback.rs | 콜백 수신기: std TcpListener 비차단, 연결마다 작업 스레드(`thread::scope`, 동시 `MAX_CONNS` 16·넘으면 즉시 닫음, 결과는 채널·유휴 200ms recv_timeout), 읽기·쓰기 각 300ms·요청 머리 8KiB, 끝날 때 모두 join(패닉 → Io). Shape ChatGpt(127.0.0.1) · OpenRouter(localhost, `[::1]` AddrInUse 면 새 포트로 3회, 그래도 실패면 WARN 후 v4만). 결과 Code \| Fail(Bind·Denied·Refused·NoCode·Io·Expired·Cancelled) |
| cli_login_tests.rs · cli_session_tests.rs | 가짜 CLI(Linux sh, 다른 모듈 테스트용 `start_fake`) / 마감·취소·손자까지 0개·두 번째 start·코드 검사·쓰기 상한·로그아웃·주소 찾기(색·OSC 8·거부 예) (T12.4·T12.15) / 주소·이벤트 순서·콜백 재진입·끝난 뒤 url None |
| pkce_tests.rs · loopback_tests.rs · openrouter_tests.rs · jwt_tests.rs | RFC 7636 예제 / 실제 TCP 위조 콜백 9종·폭주 60개·상한 초과·헤더 4종·8KiB·취소·마감·포트 실패·IPv6 / 가짜 교환·브라우저로 성공·거절 무시·실패 번역·카드·잠김 전후·취소·로그에 비밀 없음 / 미리 서명한 토큰·공개키 n·e 만(개인키는 만들고 버림): alg 혼동·kid·서명 변조·iss·aud·azp·exp 경계·nonce·크기·JWKS 깨짐 |

규칙
- 수치(마감·출력 `cliLoginOutputMaxBytes`·코드 길이·쓰기 횟수·`idTokenMaxBytes`·`jwksMaxBytes`·`jwksMaxKeys`, 주소는 `linkUrlMaxBytes`)는 limits.json 이 원천. 루프백 8KiB·200ms·300ms·16·JWT 시계 오차 60초는 설계 값으로 코드 상수(메인 결정 2026-12-15)
- CLI 로그인 인자는 고정(claude `auth login`·`auth logout`, codex `login`·`logout`), agy 는 버튼 없음(F12). env 는 exec 와 같은 함수로 정리, 키 env 넣지 않음, cwd 는 임시 작업 폴더
- `on_event` 콜백은 세션 스레드에서 락 없이 불린다 — 안에서 `Sessions` 를 불러도 되고, 자기 세션 cancel 은 기다리지 않고 표시만 한다. 콜백에서 다른 연결을 cancel 하지 않는다(워커끼리 join 교착). 화면 전달은 비차단으로(settings 는 mpsc 로 넘김)
- 끝 이벤트(성공·실패·취소·마감)와 로그아웃 뒤 상태 재확인, 앱 전체에서 로그인·로그아웃 하나는 settings 의 `Logins` 몫(V-7)
- 한계(받아들임): 자식이 스스로 끝났을 때 손자 정리 없음 · 로그인 주소는 허용 호스트 첫 주소(P30 실측 뒤) · codex 호스트 `auth.openai.com` [추정, P30] · 로컬 악성 프로세스의 연결 폭주(초당 ~50개↑)는 로그인 실패 가능 · 인가 주소의 state 는 브라우저 실행 인자로 보임(알아도 방해만) · 교환 직전 확인과 저장 사이 잠김은 OpenRouter 쪽 키만 남음 · accept 오류는 Io · `connections_over_the_limit_are_closed` 시간 의존 · 정적 페이지 문구는 카탈로그로 옮길 것 · 계정 종류 claim 이름 [모름, P30]
- 루프백: 127.0.0.1(·::1)·임의 포트. state 없음·틀림·깨진 쿼리·지정 경로 밖 → 404 후 계속 대기(2026-12-15 사용자 확정, OpenRouter 거절은 state 가 없어 취소·마감으로 끝남). state 맞을 때만 `access_denied` → 조용히, 그 밖 error·code 없음 → 저장 없이 E_LOGIN. 응답 no-store·CSP `default-src 'none'`·no-referrer·nosniff
- 갱신 토큰은 받은 즉시 키링 교체 후 메모리 갱신, 갱신은 한 번에 하나. 늦은 응답·동시 401 규칙은 V-4. 접근·ID 토큰은 메모리에만
테스트: `cargo test -p popeditor ai::auth` — 가짜 CLI·가짜 서버만. 실제 로그인은 P30 에서 사용자 승인 때만
