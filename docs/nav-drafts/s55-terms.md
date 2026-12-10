# 단계 5.5 자료 — AI 구독 연결 약관 확인 (2026-12-10, 공식 문서 직접 읽음)
### Claude 구독 — https://code.claude.com/docs/en/legal-and-compliance (갱신일 표시 없음)
- [실측] 금지: "third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users" · "may not collect, store, or intermediate Claude.ai credentials or session tokens — sign-in … must complete through Anthropic's own flow"
- [실측] 허용: "an end user signing in to the unmodified Claude Code binary with their own Claude subscription" · 조건 "The Claude Code binary must not be modified"
- [실측] Agent SDK 로 제품을 만드는 개발자는 API 키 인증을 쓰라고 함
- [추정] 우리 방식(사용자가 `claude auth login` 으로 직접 로그인, 앱은 수정 안 한 공식 claude 를 실행만, 자격 증명을 읽거나 저장하지 않음, 무료 로컬 앱)은 허용 문구에 가깝지만 문서가 이 경우를 직접 말하지 않음 — 회색 지대. 앱 안에서 Claude 계정 OAuth 를 직접 구현하는 것은 명백히 금지
### ChatGPT — https://developers.openai.com/siwc/token-sharing-open-source (+ sign-in · models-and-inference · ui-ux-guidelines · preview-limitations)
- [실측] 공식 지원: "ChatGPT plan usage for open-source and locally hosted apps", 유료·원격 앱은 관심 신청서. 심사·client secret·파트너 키 없음
- [실측] 흐름: 첫 등록 `client_id=dynamic_agent_client` → 콜백이 준 발급 id 저장·재사용, `ext_agent_host_id`(고정, `urn:uuid:` 허용)·`agent_name_hint`=앱 이름, PKCE S256, redirect `http://127.0.0.1:<포트>/auth/callback`("Do not substitute with localhost", 포트만 바뀔 수 있음), ID 토큰 서명·iss·aud·exp·nonce 검증, refresh 토큰 회전(갱신 때 함께 교체), 저장 파일은 소유자만·로그 금지
- [실측] 호출: `POST https://api.openai.com/v1/responses`(Bearer, `store:false`·`stream:true`, `response.completed` 뒤에만 성공, system 역할 항목 거부, temperature 등 여러 필드 금지), `backend-api` 금지. 모델 = `GET /v1/models` 중 `visibility=="list"`
- [실측] 한도 오류 `subscription_sharing_usage_limit_exceeded`·`…_unavailable`(스트림 도중에도 올 수 있음)
- [실측] 화면 지침: 버튼 "Continue with ChatGPT" · 첫 사용 안내 1회("You're using your ChatGPT plan" …) · 입력칸 근처 "Using ChatGPT plan" + "Manage usage"(chatgpt.com/settings/usage) · 한도 오류 때 Manage usage 가 주 버튼
- [모름] 갱신 요청 형식·토큰 수명 원문(예시 3600초)·preview 제한 세부·한국어 표기 허용 여부

## 사전 확인 (2026-12-10, 공식 문서)
- OpenRouter PKCE(openrouter.ai/docs/use-cases/oauth-pkce): `https://openrouter.ai/auth?callback_url=…&code_challenge=…&code_challenge_method=S256`, `state` 지원(콜백에 그대로, 거절 때는 안 옴), "Localhost callbacks are supported on any port"(예 `http://localhost:51423/callback`) — `127.0.0.1` 은 문서에 없음 [모름] → OpenRouter 콜백은 `localhost`, ChatGPT 는 `127.0.0.1`("Do not substitute with localhost") 로 서로 다르게. 키 교환 `POST /api/v1/auth/keys` `{code, code_verifier, code_challenge_method}` → `{key}`, 기본 만료 없음(선택 `expiration`)
- OpenRouter 모델 목록 `GET /api/v1/models`(인증 선택): 가격은 문자열, 무료 = `"0"`(`:free` 접미), `"-1"` 은 동적 라우터(제외). 예시 518개 — 상한 500개 가정은 부족할 수 있음
- 이미지 상한: Anthropic 이미지당 10MB(base64)·8000px·요청 128MB / OpenAI 요청 512MB·이미지당 MB 상한 없음(패치 기준) / Gemini 인라인은 요청 전체 20MB(글+이미지)
- ChatGPT 갱신: `POST https://auth.openai.com/api/accounts/oauth/token` form `grant_type=refresh_token`·발급 `client_id`·`refresh_token`·`resource=https://api.openai.com/v1` → `access_token`·`refresh_token`·`id_token`·`expires_in`(3600)·`earliest_refresh_at`. 갱신 토큰 30일, 갱신마다 새 30일 토큰(직렬화). 로그아웃 = discovery 의 `revocation_endpoint` 에 `token`·`token_type_hint=refresh_token`·`client_id`. 토큰 길이 [모름]
- Windows 자격 증명 blob 상한 2560바이트(CRED_MAX_CREDENTIAL_BLOB_SIZE) [추정 — 구현 때 실측]
- claude 로그인 실측(2026-12-10, claude 2.1.341, 격리 HOME·가짜 브라우저, 사용자 승인): TTY 없이(stdin /dev/null) `claude auth login` → `BROWSER`/`xdg-open` 으로 `https://claude.com/cai/oauth/authorize?…` 를 1회 열고, stdout 에 `Opening browser to sign in…` / `If the browser didn't open, visit:` / `https://claude.ai/oauth/authorize?…` / `Paste code here if prompted >` 를 출력한 뒤 코드 입력을 기다리며 스스로 끝나지 않음(15초 뒤 종료). DISPLAY 없어도 같은 출력. 종료 코드로는 '브라우저 못 띄움'을 구분할 수 없고, 주소 줄은 늘 출력됨. 로그아웃 `claude auth logout`(옵션 없음). 로그인 옵션 `--claudeai`(기본)·`--console`·`--email`·`--sso`. 실제 OAuth 완료 뒤 스스로 끝나는지·Windows 동작 [모름]

## P1 사전 확인 결과 (2026-12-10)
- 크레이트[실측 cargo metadata]: reqwest 0.13.5(MIT OR Apache-2.0, 지금은 tauri-plugin-updater 경유, rustls·json·stream·system-proxy 켜짐 — 직접 의존은 `default-features = false` 로 같은 기능만, 기본 기능이면 aws-lc-rs 계열이 새로 들어옴[추정]) · ring 0.17.14(Apache-2.0 AND ISC, rustls 경유) · zune-jpeg 0.5.15(MIT OR Apache-2.0 OR Zlib) · png 0.18.1(MIT OR Apache-2.0) · jpeg-encoder 0.7.1((MIT OR Apache-2.0) AND IJG, 새 의존)
- OpenAI discovery[실측]: issuer `https://auth.openai.com` · authorize `/api/accounts/authorize` · token `/api/accounts/oauth/token` · revoke `/api/accounts/oauth/revoke` · jwks `/.well-known/jwks.json`(RSA 4개) · ID 토큰 RS256 · PKCE S256
- 스트림 끝[공식 문서]: Anthropic `message_stop`(중간 `event: error` overloaded_error, 529 과부하·429 rate_limit, `retry-after`) · OpenAI Responses `response.completed`(실패 `response.failed`·`error`·`response.incomplete`) · OpenRouter `data: [DONE]`, `: OPENROUTER PROCESSING` 주석 무시, 도중 오류는 청크 `error` + `finish_reason: "error"`(HTTP 200) · Gemini 키 헤더 `x-goog-api-key`, 끝 이벤트·구조화 칸은 문서 미확인[모름 → P10 에서 API 참조 확인]
- ChatGPT 화면 지침[공식 문서]: 첫 로그인 한 번 안내 창 · 사용량 요약 근처 `사용량 관리`(https://chatgpt.com/settings/usage) · 입력칸/모델 고르기 근처 요금제 사용 표시 · 한도 때 `사용량 관리` 주 버튼 · 버튼 문구 현지화 규칙은 문서에 없음[모름 — 한국어 `ChatGPT로 계속하기` 유지] · 모델 목록 `GET /v1/models` 의 `models[]` 중 `visibility=="list"`, `display_name` 표시·`slug` 를 model 로, 계정 바꾸면 다시 조회
- WebKitGTK 2.52.6(Ubuntu, 4.1)[실측 Xvfb]: `prefers-color-scheme` 가 GTK 밝기 설정을 따르고 바꾸면 change 이벤트 옴(→ 화면 테마는 matchMedia 로 충분, OS 제목줄 색만 백엔드) · spellcheck 설정 켜짐·en_US/ko_KR 사전 있음, 밑줄 표시는 [모름] · `navigator.clipboard.writeText` 동작(로그인 주소 `복사` 대체 불필요)
- codex: 개발 기계에 설치 안 됨(2026-12-10 사용자) → codex 로그인 동작은 P30 또는 단계 7, 그 전까지 claude 와 같은 처리로 가정
