# 단계 5.5 — ChatGPT 앱 직접 로그인 연결 제거: 제거 목록·발주 분할안 (초안)

상태: 초안 (architect, 2026-12-15) · 근거: docs/spec/popeditor.md F12 첫 줄(2026-12-15 사용자 확정)
범위: 코드에서 연결 `chatgpt`(HTTP 구독)와 그 전용 로그인 기반(JWT·토큰 교환·루프백 127.0.0.1 모양)을 없앤다. 연결 8종 → 7종, 구독 우선순위 claude→codex→agy.
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`

## 0. 핵심 사실 (설계를 정한 것)

- `[실측]` ChatGPT 로그인은 코드에서 연결되지 않았다: `ai/auth/mod.rs`·`ai/http/mod.rs` 에 `expect(dead_code, reason = "P20…")` 가 붙은 jwt·loopback·pkce·auth_tokens, `settings_login` 은 claude·codex·openrouter 만, `http/run.rs` 방언 표에 chatgpt 없음(`runnable("chatgpt") == false`). 그래서 운영 경로에 영향 없이 지울 수 있는 "죽은 기반"(A 묶음)과, 연결 표에서 id 하나를 빼는 "살아 있는 변경"(B 묶음)으로 나뉜다.
- `[실측]` 설정 정규화는 연결 표에서 파생된다(`settings/store.rs` `normalize`·`subs()`·`sub_list`): conn 표에서 chatgpt 를 빼면 v2 파일의 `order`·`disabled`·`models` 속 `chatgpt` 는 읽을 때 자동으로 빠진다. `ai.chatgpt` 칸은 `from_v2` 가 읽지 않으면 무시되고, 다음 저장(`write` 는 Prefs 만 씀)에서 사라진다.
- `[실측]` `ring` 직접 사용은 `ai/auth/jwt.rs` 한 곳. Cargo.lock 에서 `ring` 은 `rustls`·`rustls-webpki` 가 계속 쓴다 → 직접 의존만 빠지고 잠금 파일에는 `popeditor` 의존 목록의 `"ring"` 한 줄만 줄어든다.
- `[실측]` 화면 타입 `AiOverview`·`ConnRow`·`ConnId` 는 손으로 쓴 `app/src/ipc/settings.ts` 다. 앱 크레이트에는 ts-rs derive 가 없다(ts-rs 는 core 만). 재생성 필요 없음.
- `[실측]` 앱은 키링 `popeditor:chatgpt` 에 운영 경로로 쓴 적이 없다(로그인 미연결). 키링 정리 코드 불필요 `[추정 — 개발자 PC 의 테스트 잔여물은 격리 키링]`.

## 1. 지울 것

### 1-1. 파일 통째 (A 묶음, 운영 경로 밖)
| 파일 | 줄 | 근거 |
|---|---|---|
| app/src-tauri/src/ai/auth/jwt.rs · jwt_tests.rs | 211 · 222 | ChatGPT ID 토큰 검증 전용, ring 유일 사용처 `[실측]` |
| app/src-tauri/src/ai/http/auth_tokens.rs · auth_tokens_tests.rs | 197 · 342 | ChatGPT 토큰 교환·JWKS 전송 전용(`exchange_chatgpt`·`fetch_openai_jwks`) `[실측]` |

### 1-2. 파일 안 항목
| 위치 | 지울 것 | 비고 |
|---|---|---|
| src-tauri/Cargo.toml | `ring = { version = "0.17", … }` 줄 | Cargo.lock 은 `cargo check` 로 갱신(`popeditor` 의존 목록의 `"ring"` 만 빠짐) |
| ai/auth/mod.rs | `mod jwt;` 와 그 `expect(dead_code)`, loopback·pkce 의 `expect(dead_code)`(더 이상 죽은 항목이 없으면) | 남겨 두면 `unfulfilled_lint_expectations` → clippy `-D warnings` 실패 `[추정 — clippy 로 확인]` |
| ai/http/mod.rs | `mod auth_tokens` 와 그 `expect(dead_code)` | 같은 이유 |
| ai/auth/loopback.rs | `Shape::ChatGpt`(127.0.0.1·`/auth/callback`) | `[제안]` 변형 하나만 남는 `Shape` enum 은 지우고 `bind()` 인자 없앰(openrouter.rs 호출 1곳 수정). 대안: enum 유지(파일 1개 덜 건드림, 한 변형 enum 이 남음) |
| ai/auth/pkce.rs | `nonce()`(ID 토큰 전용) · `ct_eq` 주석의 "ID 토큰 nonce" | `ct_eq` 는 `state_matches` 가 계속 씀 → 남김(`pub(crate)` → 비공개로 좁힘 `[제안]`) |
| shared/limits.json + crates/core/src/limits.rs | `idTokenMaxBytes`·`jwksMaxBytes`·`jwksMaxKeys`·`oauthTokenMaxBytes`·`oauthExpiresMaxSecs`(구조체 필드·테스트 assert 포함, 88줄 뒤 쉼표 정리) | `authExchangeDeadlineSecs`·`authExchangeMaxBytes` 는 OpenRouter `auth_keys` 가 씀 → 남김 `[실측]`. 다른 ChatGPT 전용 키 없음 `[실측]`. 구조체에 `deny_unknown_fields` 없음 → JSON 키만 먼저 지우면 필드 누락 오류, 두 파일은 한 발주로 |
| ai/conn.rs | `CONNS` 의 chatgpt 행(`[Conn; 8]` → 7), 테스트 4개 기대값(행·우선순위·target·허용 호스트에서 `auth.openai.com` 빠짐), `serializes_without_secrets` 의 `CONNS[7]` → openrouter 찾기 | 모듈 머리 주석 "8종" |
| ai/catalog.json | `"chatgpt"` 칸 | catalog.rs 는 `CONNS.len()` 과 비교 → 같은 발주 필수(아니면 첫 사용 panic) |
| ai/links.rs | `login:chatgpt` 분기(`"chatgpt" \| "codex"` → `"codex"`), 인라인 테스트의 `login:chatgpt` | `CHATGPT_LOGIN_HOSTS` 는 codex 가 씀 → 남김, 이름 `CODEX_LOGIN_HOSTS` 로 바꿈 `[제안]`. `usage`(chatgpt.com/settings/usage)·`FIXED_HOSTS` 의 `chatgpt.com` 은 질문 Q2 에 따름 |
| ai/overview.rs | `sub_state` 의 `Transport::Http` 구독 분기(ChatGPT 갱신 토큰 잠김 → CheckFailed), `Inputs.keys`·`Board.locked` 주석의 chatgpt | HTTP 구독이 없어 도달 불가 → 지움 `[제안]` |
| ai/fetched.rs | `RefreshFail::Unsupported` 주석·137줄 주석의 chatgpt(P21), `Group::Sub` 갈래 사유 글자 | 갈래는 match 완전성 때문에 남김(사유만 "subscription has no model list") |
| ai/keys.rs | 70줄 주석의 "ChatGPT 토큰" | `register_all` 키링 항목 5 → 4 는 표에서 자동 |
| ai/http/run.rs · openai.rs · image.rs · classify.rs | ChatGPT(P21) 주석 4곳 | 동작 불변. openai 본문 규칙(system 금지·store false)은 OpenAI 키 연결 그대로 유지 |
| settings/mod.rs | `Prefs.chatgpt`·`struct Chatgpt` | |
| settings/store.rs | `AiOut.chatgpt`·`from_v2` 의 `chatgpt(...)`·`fn chatgpt`·`is_host_id`·`new_host_id`·`HOST_PREFIX`, 머리 주석 형식 줄 | `getrandom` 은 pkce 가 계속 씀 |
| settings/migrate.rs | v1→v2 의 chatgpt 끼우기(20줄)와 주석 | 결과: v1 order 는 그대로(정규화가 빠진 구독을 뒤에 붙임) |
| settings/conn_commands.rs | `ORDER_EXAMPLE` → `["claude","codex","agy"]`, 71·74·82줄 주석(5개·8종·ChatGPT) | `settings_set_order` 는 `subs()` 길이로 검사 → 3개 정확히 `[실측]` |
| settings/dto.rs · jobs/lifecycle.rs · jobs/select.rs 머리 | "8종" 주석 | |
| jobs/select.rs | `!runs(id)` → `L_AI_STATUS_NOT_SUPPORTED_YET` 갈래 | 질문 Q3. 명세 F12 295줄 "마지막 방언이 붙을 때 이 제한과 문구를 지운다" 조건이 chatgpt 제거로 충족 |
| shared/messages.ko.json | `L_CONN_CHATGPT`·`L_CONN_CHATGPT_FULL`(+ Q3 이면 `L_AI_STATUS_NOT_SUPPORTED_YET`) | conn.rs·UsagePopup.tsx 가 안 쓰게 된 뒤 |
| app/src/ipc/settings.ts | `ConnId` 의 `"chatgpt"`, (Q2) `LinkTarget` 의 `"usage"` | |
| app/src/features/settings/usage/usageStore.ts | `c.id === "chatgpt"` 링크 분기·주석 | |
| app/src/features/settings/usage/UsagePopup.tsx | (Q2) `UsageLink` 의 `"usage"`·`L_CONN_CHATGPT` 라벨 | |

### 1-3. 테스트 기대값
원칙 `[제안]`: **실패하는 테스트만 고친다.** `chatgpt` 를 "거부되는 id" 로 쓰는 테스트가 그대로 통과하면 "없앤 id 거부" 회귀 사례로 둔다(이름에 chatgpt 가 든 테스트는 이름만 바꿔도 됨). 실패가 확실하거나 의미가 뒤집히는 것:
- ai: conn.rs 인라인 · overview_tests(PRIO·HTTP 구독·잠김 316~326) · keys_tests 89~91·145(target("chatgpt")) · links.rs 인라인
- ai/http: client_tests 115(`conn("chatgpt")` → openrouter 로 E_LOGIN)·364(auth.openai.com 허용 → 삭제 또는 거부로) · anthropic_tests `dialectless_http_conn_is_no_provider_without_key_read`(방언 없는 HTTP 연결이 없어짐 → 삭제하고 "CONNS 의 모든 Http 연결은 방언이 있다" 불변 테스트 1개로 대체) · openai_tests 309~313 · models_tests 279(통과하면 둠)
- ai/auth: loopback_tests 의 `start_chatgpt` 12곳 → OpenRouter 모양(테스트는 127.0.0.1:port `/callback` 로 접속, v4 는 계속 127.0.0.1 에 묶임 `[실측]`) · pkce_tests 의 nonce · cli_login_tests 479(통과하면 둠)
- jobs: select_tests 31·128~129·199~213
- settings: store_tests(SUBS·chatgpt 칸 저장·hostId 3개·v1→v2 385~413) · conn_tests(order·모델 126·143·뷰 202~224) · commands_tests(order 4개 → 3개, 356 `reads == 5` → 4) · login_tests 148~156(Q2 가 지움이면 `usage:anthropic` 로) · model_tests 190·login_session_tests 329·usage_commands_tests 122·usage_prefs_tests 143·207(통과하면 둠)
- 화면: usageStore.test(36·42·123·294~298·408) · UsageStatus.test(29·105~109) · UsageBar.test 179~184(Q2)
- 새 테스트(store_tests): ① v2 파일 `order:["claude","chatgpt","codex","agy"]`·`disabled:["chatgpt"]`·`models.chatgpt`·`ai.chatgpt{…}` → 읽으면 chatgpt 없음, 다시 저장한 파일에 `chatgpt` 글자 없음 ② v1 → v2 에 chatgpt 를 끼우지 않음(T12.23 갱신)

## 2. 남길 것과 이유

| 남김 | 이유 |
|---|---|
| ai/auth/pkce.rs(`pkce`·`state`·`state_matches`·`ct_eq`·`Secret`) | OpenRouter PKCE 로그인 `[실측 openrouter.rs 37~39]` |
| ai/auth/loopback.rs(OpenRouter 모양, 404 무시·폭주 상한 등 전부) | OpenRouter 콜백 |
| ai/http/auth_keys.rs · limits `authExchange*` | OpenRouter 키 교환 |
| conn.rs `api.openai.com`(openai 행) | OpenAI API 키 연결 |
| `CHATGPT_LOGIN_HOSTS`(이름 바꿈 제안) = `auth.openai.com` | codex CLI 로그인 주소 검사 |
| mod.rs `PROVIDERS` codex `display_name: "ChatGPT/Codex"`·화면 테스트의 `ChatGPT/Codex` | F2 3행 표시 이름(Codex CLI). 옛 rows 는 화면 발주 뒤 지우는 별도 정리 대상 — 이번 범위 아님 |
| messages `L_AI_GUIDE_INSTALL_HELP_CODEX`("ChatGPT에게 'Codex CLI 설치 방법'…") | F2 사용자 확정 문구, ChatGPT 는 물어볼 AI 이름 |
| ai/usage/codex.rs(`chatgpt_base_url`·`ChatGPT-Account-Id`)·http/usage.rs(`chatgpt.com/backend-api/wham/usage`)·status_tests "Logged in using ChatGPT" | F13 Codex 사용량·codex CLI 출력 |
| openai.rs 본문 규칙(system 금지·`store:false`) | OpenAI 키 연결 동작, `store:false` 는 별도 사용자 확정(F12 296줄). 규칙 완화는 범위 밖 |
| `ai::run::runnable`·`http::run::supported`·방언 없음 → NoProvider | jobs 실행 대상 단일 원천 + 방어. 새 불변 테스트가 지킨다 |

판정: Codex CLI 쪽 "ChatGPT" 문구는 **모두 유지** — ChatGPT 요금제를 Codex CLI 로 쓰는 것이 F12 첫 줄의 결론이다.

## 3. 발주 분할

순서 원칙: A 묶음(죽은 기반)은 발주마다 워크스페이스 전체가 초록. B 묶음은 B1(연결 표) 뒤 다른 모듈 테스트가 B6 까지 빨간 상태로 남는다(컴파일은 계속 됨 — chatgpt 는 문자열 id 라 `[Conn; 8]` 외 타입 영향 없음 `[실측]`). B 는 모듈 필터 테스트로 완료 판정, 전체 초록·커밋은 B 끝에 한 번 `[제안]`.

| 이름 | Files | 완료 기준 | 테스트 | 앞선 것 |
|---|---|---|---|---|
| A1 jwt·ring | ai/auth/jwt.rs(삭제)·jwt_tests.rs(삭제)·ai/auth/mod.rs·Cargo.toml·Cargo.lock | jwt 모듈·ring 직접 의존 없음, `cargo tree -p popeditor -i ring` 경로가 rustls·rustls-webpki 뿐 | clippy·`cargo test -p popeditor ai::auth` | — |
| A2 loopback 모양 | ai/auth/loopback.rs·loopback_tests.rs·ai/auth/openrouter.rs·ai/auth/mod.rs | `Shape` 없음(또는 OpenRouter 하나), 루프백 테스트가 OpenRouter 모양으로 같은 위조 콜백·폭주·마감 시나리오 통과 | `ai::auth` | A1(mod.rs) |
| A2b pkce nonce | ai/auth/pkce.rs·pkce_tests.rs·ai/auth/mod.rs | `nonce` 없음, auth/mod.rs 에 `expect(dead_code)` 없음(남은 죽은 항목이 없을 때) | `ai::auth`·clippy | A2 |
| A3 토큰 전송 | ai/http/auth_tokens.rs(삭제)·auth_tokens_tests.rs(삭제)·ai/http/mod.rs·ai/http/run.rs·ai/http/image.rs(주석만) | auth_tokens 모듈 없음, http 안 ChatGPT(P21) 주석 없음(classify.rs 는 A4, openai.rs 는 B3) | `ai::http`·clippy | — (A1 과 병렬 가능) |
| A4 P21 대기 코드 (Q4) | ai/http/classify.rs·client.rs·client_tests.rs·ai/http/mod.rs | `app_error`·`Reply.status`(P21 대기) 처리 결정대로, http/mod.rs 의 P21 `expect` 없음 | `ai::http`·clippy | A3 |
| A5 한계 키 | shared/limits.json·crates/core/src/limits.rs | 5개 키·필드 없음, `check_all` 통과 | `cargo test -p popeditor-core limits`·워크스페이스 | A1·A3 |
| B1 연결 표 | ai/conn.rs·ai/catalog.json·ai/links.rs·ai/keys.rs·ai/keys_tests.rs | CONNS 7행·구독 claude→codex→agy·카탈로그 7칸·`login:chatgpt` 거부 | `ai::conn ai::catalog ai::links ai::keys` | A 묶음 끝 `[제안]`(독립이지만 커밋 분리) |
| B2 상태 판정 | ai/overview.rs·overview_tests.rs·ai/fetched.rs·ai/fetched_tests.rs | HTTP 구독 분기 없음, 배지 3점·잠김 테스트가 키·OpenRouter 로 | `ai::overview ai::fetched` | B1 |
| B3 http 테스트·주석 | ai/http/client_tests.rs·anthropic_tests.rs·openai_tests.rs·openai.rs·models_tests.rs | `ai::http` 통과, "모든 Http 연결은 방언이 있다" 테스트 추가 | `ai::http` | B1 (A4 와 같은 파일 없으면 병렬) |
| B4 jobs | jobs/select.rs·select_tests.rs·jobs/lifecycle.rs·shared/messages.ko.json(Q3) | select_tests 에 chatgpt 없음, (Q3) NOT_SUPPORTED_YET 갈래·문구 없음 | `cargo test -p popeditor jobs::` | B1 |
| B5 설정 형식 | settings/mod.rs·store.rs·store_tests.rs·migrate.rs | §1-3 새 테스트 ①② 통과, `Chatgpt` 없음 | `settings::store`(store_tests 필터) | B1 |
| B6 설정 명령 | settings/conn_commands.rs·conn_tests.rs·commands_tests.rs·dto.rs·login_tests.rs | `settings::` 전체 통과 → **이 시점에 워크스페이스 전체 초록** | `cargo test --workspace`·clippy·fmt | B1·B5(같은 모듈 테스트 전체 판정) |
| T1 화면 연결 id | app/src/ipc/settings.ts·usageStore.ts·usageStore.test.ts·UsageStatus.test.tsx | `ConnId` 에 chatgpt 없음, 링크 분기 없음 | `npm run typecheck`·`lint`·`test` | — (백엔드와 독립) |
| T2 링크·문구 (Q2) | ipc/settings.ts·UsagePopup.tsx·UsageBar.test.tsx·shared/messages.ko.json | `usage` 대상·`L_CONN_CHATGPT*` 없음 | npm 3종 + `cargo test -p popeditor` (문구 원천 공유) | T1·B1·B4(messages 순차) |

- 병렬: A1∥A3 → A2·A4 → A2b·A5. B1 뒤 B2·B3·B4·B5 병렬(파일 겹침 없음), B6 는 B5 뒤. T1 은 언제든, T2 는 마지막.
- 발주 수 14(Q2·Q3·Q4 가 "유지"면 A4·T2 는 줄거나 빠짐). 모두 완료 기준 1개·파일 5개 이하.
- 줄 수 영향: 모두 감소. 늘 수 있는 곳은 store_tests(478줄, hostId 테스트 3개 빠지고 새 테스트 2개 → 500 안 `[추정]`)·overview_tests(335)·loopback_tests(312, 바꾸기 위주). client.rs(349) 는 줄어듦. 350/500 초과 예상 없음.
- 공통 Note: 동시 발주가 있으면 바꾼 파일만 rustfmt · 주석 처리 코드·안 쓰는 코드 남기지 않음 · 외부 앱 이름 금지 · `expect(dead_code)` 는 죽은 항목이 사라지면 같이 지움.

## 4. 문서 영향 (코드 밖, documenter·메인 몫 — 이 초안은 고치지 않음)

- docs/design/connect.md (32곳 `[실측]`): V-1 허용 호스트(auth.openai.com·chatgpt 행), V-2 연결 표 8종, V-3 설정 칸·이전(chatgpt 끼우기 → 안 끼움, `ai.chatgpt` 버림, formatVersion 2 유지 결정 — Q1), V-4 키링 갱신 토큰, V-6 루프백 두 모양·ID 토큰, 공개 명령 표(`settings_set_order` 구독 3개)
- docs/nav-drafts/s55-structure.md: P9 행(ChatGPT 모드 플래그), P20·P21·P22 행 → 취소 표시, P23 행, F1(P26a) 의존의 P22, P30 행(8종·ChatGPT 실제 로그인·갱신 토큰 길이), 375 직렬 경로, 381~382 묶음 ⑤⑥, §7-4(ring)
- docs/spec/popeditor.md: 첫 줄이 덮지만 남는 낡은 줄 — 25(배지 구독 4점), 131·132(E_LOGIN·E_LIMIT ChatGPT), 236·237(짧은 이름·연결 목록), 257~260, 266~267, 272~278(D5 이전 포함), 283, 288, 297, 302(T12.5·T12.10·T12.13·T12.16·T12.23), 314(F13 링크), 339
- docs/mem.md 10줄(P20~P22 다음 할 일), docs/roadmap.md 18줄 확인
- 안내 파일 6곳: app/src-tauri/CLAUDE.md(ring "ai/auth 서명 검증") · ai/CLAUDE.md(8종·우선순위·fetched·links·keys 5개) · ai/auth/CLAUDE.md(역할·jwt·Shape·P20/P21 진입점·limits) · ai/http/CLAUDE.md(역할·auth_tokens·정확한 주소 예외·E_LOGIN 대상·키 헤더) · settings/CLAUDE.md(ChatGPT 등록 정보·구독 4개·HTTP 연결 5개·Chatgpt) · jobs/CLAUDE.md(키링 항목 5개). app/src/features/settings/CLAUDE.md 는 Q2 가 지움이어도 "링크 줄" 일반 표현이라 그대로 `[실측]`
- docs/requirements/popeditor.md 7·23줄의 "ChatGPT/Codex" 는 Codex CLI 뜻 → 그대로
- prototype/*.html (지우지 않음, 목록만): connect-flows.html 7·147·148·151·212·214·223·280·295~298·309·321·328·350·353·355(요금제 줄·첫 사용 안내·ChatGPT 한도/로그인 상태·연결 목록) · settings-ai.html 229·307·310·327·329·342(ChatGPT 카드·`ChatGPT로 계속하기`·우선순위) · generate.html 211·269·366·378·385·434 · usage-bar.html 228·280~282·312(ChatGPT 링크) · 모든 파일 `paintBadge` 기본값의 `ChatGPT 로그인 필요` 점(index·editor·export·presets·projects·settings-general·settings-skills) · editor-a/b/c·editor·index 의 `ChatGPT/Codex` 는 Codex 뜻이라 해당 없음

## 5. 위험

1. **저장 형식** (되돌리기 어려움): formatVersion 2 를 그대로 두고 칸만 버린다 `[제안]`. 근거 — 새 판은 `ai.chatgpt` 를 무시하고 order 의 chatgpt 를 정규화로 뺀다, 옛 판이 새 파일을 읽어도 `chatgpt` 칸 없음 → hostId 새로 만들고 order 뒤에 chatgpt 를 붙일 뿐이라 양방향 안전 `[실측 store.rs normalize·from_v2]`. v0.1.0 전이라 사용자 파일은 개발 PC 뿐 `[추정]`. 다만 settings/CLAUDE.md "형식 변경은 formatVersion 올리고 migrate"·store.rs "모양을 바꾸면 버전을 올린다" 와 글자상 충돌 → connect.md V-3 에 "칸 제거는 읽기 관용으로, 버전 유지" 한 줄(ADR) 먼저. 버전을 3 으로 올리면 옛 판이 새 파일을 저장 거부(기본값)로 읽는 비용이 생김.
2. **ts-rs**: 영향 없음 `[실측]`(손으로 쓴 ipc 타입). **AiOverview**: 칸 삭제 없음, `conns` 길이만 8 → 7 → `conns:` 를 가진 화면 테스트 11곳 중 chatgpt 행을 쓰는 2곳(usageStore.test·UsageStatus.test)만 수정 `[실측]`. 옛 project.json `lastProvider:"chatgpt"` 는 편집기에서 기본 연결로 넘어감 `[실측 ChatPane.tsx initialProvider]`.
3. **중간 빨강·lint 기대**: B1~B6 사이 다른 모듈 테스트 실패(커밋 금지 구간), A 묶음에서 `expect(dead_code)` 를 남기면 clippy 실패 — 발주마다 clippy 필수.
4. `settings_set_order` 공개 계약이 "구독 4개" → "3개". 호출자는 화면 하나, 화면은 백엔드가 준 order 를 돌려보냄 → 호환 기간 불필요 `[추정]`.

## 6. 메인이 정할 것 (권장 포함)

- Q1 저장 형식 — 권장: formatVersion 2 유지 + connect.md V-3 에 ADR 한 줄 / 대안: 3 으로 올리고 migrate v2→v3
- Q2 F13 팝업 `ChatGPT 사용량 페이지 열기` 링크(`usage` 대상·chatgpt.com 고정 주소) — 권장: 지움(ChatGPT 연결 전용, T2·B1·B6) / 대안: Codex 가 연결됨일 때 같은 링크로 보임(새 F 필요, 사용자 확정 필요) / 대안: 백엔드만 남김(쓰는 곳 없는 코드 → 규칙 위반)
- Q3 `L_AI_STATUS_NOT_SUPPORTED_YET` 갈래·문구 — 권장: 지움(명세 295줄 조건 충족, 테스트할 수 있는 연결이 없어짐) / 대안: 남기고 테스트만 삭제
- Q4 `classify::app_error`·`Reply.status`(P21 에서 정한다던 것) — 권장: 지움(안 쓰는 코드 금지, 2026-12-10 사용자 확정 규칙) / 대안: 남기고 `expect` 사유만 갱신
- Q5 `Shape` enum — 권장: 지우고 `bind()` 인자 없앰 / 대안: OpenRouter 한 변형으로 유지(openrouter.rs 안 건드림)

## 7. 결정 (메인 결정 2026-12-15 — F12 첫 줄 사용자 확정을 따름, 참고 기준에도 같은 화면 요소 없음)
- Q1 formatVersion 2 유지, 칸만 버림(connect.md V-3 결정 줄)
- Q2 F13 팝업 `ChatGPT 사용량 페이지 열기` 링크와 `usage` 링크 대상 지움(백엔드·화면 모두)
- Q3 `아직 지원하지 않음` 갈래·문구 지움
- Q4 `classify::app_error`·`Reply.status` 지움
- Q5 루프백 `Shape` 지우고 `bind()` 인자 없앰
