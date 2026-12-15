# app/src-tauri/src/ai/http — HTTPS 직접 호출 (ai 하위)
역할: API 키 3사·OpenRouter 로 HTTPS 직접 호출 — 클라이언트·SSE·방언 4종(Anthropic·OpenAI Responses·Gemini·OpenRouter)·이미지 본문·모델 목록 조회·사용량 조회 전송(F13)·OpenRouter 키 교환 전송(F12). 회사 API 모양·시간 제한·재시도 규칙이 바뀔 때 수정된다. ChatGPT 직접 연결은 없음(F12 첫 줄, 2026-12-15 사용자 확정)
설계: docs/design/connect.md V-1·V-5·V-8·V-9 · 명세 F12(예외 칸)·F6(오류표)·F13 · 발주 분할 docs/nav-drafts/s55-structure.md §6 P7~P14·P19 · 사실 docs/nav-drafts/s55-terms.md
공개 진입점(ai 안에서만): `run`(`run(conn, input, load_key, route)`·`Route::PROD`·`supported(id)` — 방언 표 `dialect(id)`·`Dialect` 가 단일 원천, models 도 씀) · `models`(`fetch(conn, key, cancel) -> Vec<String>`·ModelsFail — `ai::fetched` 만) · `client`(Timing·Request·Reply·`fetch`·`stream_lines` 콜백 Result·`once` 재시도 없는 한 번) · `usage`(`get(Target, auth, cancel)`·UsageFail — ai/usage 만) · `auth_keys`(`exchange_openrouter`·ExchangeFail — ai/auth 만) · `sse`(Lines·Parser·SseEvent·End) · `classify`(HttpFail·classify·request_id·UNKNOWN_DETAIL) · `fake_server`(cfg(test), 127.0.0.1 시나리오 큐·`Step::stream(conn, text)` 방언 4종 성공 SSE·`run_at(url, input, key)` — jobs 종단 시험은 `ai::fake_cli` 재수출로)
의존
- 나가는 것: reqwest(`default-features = false`, 잠금 파일과 같은 rustls-no-provider·json·stream)·rustls(ring·std·tls12 — 클라이언트 만들기 전 기본 provider 한 번 설치, 이미 있으면 넘어감)·tokio(rt·time, macros 없음)·chrono(Retry-After 날짜)·render(`image_fit`)·redact·error·popeditor_core::limits · ai 의 `conn`(허용 호스트·키 target)·`run::ImageExt`
- 금지: tauri·storage·settings, `#[cfg]`(OS 분기), 허용 목록 밖 호스트·포트(https 는 없음·443 만. 정확한 주소만 쓰는 예외: `usage.rs` 둘·`auth_keys.rs` 하나), 리다이렉트 따라가기, 운영 빌드의 `http://`(가짜 서버 테스트만 127.0.0.1), aws-lc-rs 를 끌어오는 기능, 검사 안 한 값을 URL 경로에 넣기

| 파일 | 역할 |
|---|---|
| run.rs | 실행 경로: 방언 표(anthropic·openai·google·openrouter) → 키 읽기(없으면 KeyRead, 요청 0회) → 이미지 조각(`ImageExt::inline` 이 거짓인 SVG 는 빼고 jobs 가 글 설명으로, openrouter 는 조각 없음) → request → 공용 `collect(req, c, event, finish)` → 실행 원인 변환(E_ 코드는 여기서 정함). 원시 16MiB, 끝 이벤트 없음·끊김·상한 초과·모델 ID 거부 → BadEnvelope. 이미지 오류 → FileSize(원래 이름·10진 MB)·ImagePixels·FileBroken, 요청 0회 |
| models.rs · models_tests.rs | 모델 목록 GET 한 번(다음 페이지 안 따라감): anthropic `/v1/models?limit=500`·openai `/v1/models`·google `/v1beta/models?pageSize=500`(generateContent 지원만, `models/` 뗌)·openrouter `/api/v1/models`(인증 헤더 없음, 가격 "0" 만). 키 헤더는 방언 `headers` 재사용. 마감 10초·1MiB·500개(OpenRouter 4MiB·2000개), 개수는 거르기 전 원소 수, 넘으면 자르지 않고 Err. 원소 하나라도 이상하면 Format. 결과는 원문 ID(거르기는 `ai::fetched`). 응답 모양 [추정 — P30] |
| image.rs · image_tests.rs | 첨부 → 방언 이미지 조각: 열고 보통 파일 확인 → 픽셀 상한 → `image_fit` 긴 변 사본 → base64 → Anthropic 이미지당·Google 요청 전체(직렬화 길이)·OpenAI 요청 한도 검사. 수치는 limits.json `attachmentImage*`·`*MaxBytes`. 조각 0개면 본문 불변 / T12.14 |
| anthropic.rs · anthropic_tests.rs | 순수 방언: 본문(model·max_tokens·stream·user 메시지, 이미지 조각은 같은 메시지에)·`x-api-key`·`text_delta` 만 모음·`message_stop` 필수·글 1MiB·스트림 error 이벤트 → 상태(인증 401·권한 403·한도 429·과부하 529·api 500) / 생성·T12.2·T12.17·T12.19·키 없음·방언 없는 연결 |
| openai.rs · openai_tests.rs | 순수 방언: `POST /v1/responses` 본문(model·stream·user 입력·늘 `store: false`, 2026-12-10 사용자 확정, 이미지는 `input_image`)·`Bearer`·`response.output_text.delta` 만 모음·`response.completed` 필수(incomplete 는 실패)·failed·error 이벤트 → 상태(일부 코드 `[추정 — P30]`) / 같은 T 묶음 |
| gemini.rs · gemini_tests.rs | 순수 방언: `v1beta/models/{model}:streamGenerateContent?alt=sse`(모델 ID `[A-Za-z0-9._-]` 밖·`.`·`..`·빈 값은 None)·`x-goog-api-key`·`contents` user 하나(이미지는 `inline_data`)·`parts[].text` 만(`thought` 건너뜀)·`finishReason == STOP` 만 성공·스트림 error `code` → 상태 `[추정 — P30]` / 같은 T 묶음 |
| openrouter.rs · openrouter_tests.rs | 순수 방언: `POST /api/v1/chat/completions`(모델은 본문에만)·`Bearer`·`choices[0].delta.content` 만·`[DONE]` + finish_reason `stop` 필수·스트림 error `code` → 상태(401·403 → E_LOGIN)·첨부는 늘 안 보냄(jobs 가 글 설명으로) / 같은 T 묶음·T12.14 |
| usage.rs · usage_tests.rs | 사용량 조회 GET 한 번: 주소는 `Target`(Codex·OpenRouter) 상수와 글자까지 같을 때만·재시도 0회·`usageHttpDeadlineSecs`·64KiB·성공 아니면 본문 안 읽음. 401·403 → Refused, 429 → Limited(Retry-After 초, 상한은 ai/usage 캐시가 자름), 3xx → Status. 인증 값 redact 등록은 호출자 몫 / T13.11 redirect·T13.13 |
| auth_keys.rs · auth_keys_tests.rs | OpenRouter 키 교환 POST 한 번·재시도 0·`authExchangeDeadlineSecs`: `openrouter.ai/api/v1/auth/keys` JSON {code, code_verifier, S256} → `key`(1~512 보이는 ASCII, `authExchangeMaxBytes`). 400·401·403 → Refused, 5xx → Busy, 마감·연결 → Network, 그 밖 → Status, 형식·크기 → BadResponse. 받은 키 redact 등록은 호출자 몫 |
| client.rs · client_tests.rs | 동기 진입점(호출마다 current-thread 런타임)·허용 URL 검사·시도·재시도·취소·본문 상한·키 헤더 sensitive·측정 한 줄. 348줄 — 늘리려면 먼저 나눔 / T12.2·T12.3·T12.18·T12.19(classify detail 포함)·취소·연결 10초·상한·허용 밖 호스트·포트 |
| sse.rs · sse_tests.rs · classify.rs | 줄 나누기(64KiB, 선형 훑기)·SSE 이벤트 조립(원본 바이트로 크기 셈, 주석 줄 버림)·End::Clean/Cut / 순수: 상태+본문 → HttpFail(Blocked·TooLarge 포함), E_ 코드는 run.rs 원인 변환이 정함 |
규칙
- 취소는 100ms `tokio::time::timeout` 루프로 플래그 확인(1초 안 취소, 메인 결정 2026-12-10). 재시도 대기도 전체 마감 안
- 시간: 연결 10초 → E_NETWORK · 생성 시도마다 180초(호출자가 deadline 으로) · 모델 목록 10초(생성용 재시도 규칙이 마감 안에서 따라옴, 메인 결정 2026-12-15) · 사용량 조회 10초 · 키 교환 15초
- 상한: 생성 모은 텍스트 1MiB(방언마다 검사) + 원시 스트림 16MiB · SSE 줄·이벤트 하나 `sseEventMaxBytes`(64KiB) · 모델 목록 1MiB·500개(OpenRouter 4MiB·2000개) · 키 교환 64KiB · 오류 본문 8KiB — 수치는 모두 limits.json
- 재시도(생성): 429·503·529 만, 본문 읽기 전 2초·5초 뒤 최대 2회, `Retry-After` 는 min(값, 20)초. 스트림 도중 오류는 재시도 없음
- 상태 → 코드: 401·403 → E_KEY(키)·E_LOGIN(OpenRouter) · 429 → E_LIMIT · 연결 실패 → E_NETWORK · 5xx·529 → E_AI_BUSY · 끝 이벤트 없이 끝남 → E_BAD_RESPONSE(jobs 가 1회 재요청) · 그 밖 → `<연결> 오류: <첫 줄 500자, 가림>` — 본문이 `{`·`[` 로 시작하면 JSON 의 `error.message` 만(없거나 못 읽으면·8KiB 잘림 포함 UNKNOWN_DETAIL, 메인 결정 2026-12-15), 원문 금지
- 키는 헤더만(Anthropic `x-api-key`, OpenAI·OpenRouter `Authorization: Bearer`, Google `x-goog-api-key`). URL·로그·오류 params·로그 줄에 키·code·verifier·첨부 파일 이름 금지, 보내기 전 redact 등록
- 방언 파일은 순수, 네트워크는 client.rs 만. 방언을 붙이면 run.rs 방언 표에 등록(jobs 실행 대상이 자동으로 풀림). 임시: 강도·출력 상한 미전송·anthropic max_tokens 32000 · 기본 모델 = 고정 목록 첫 모델(메인 결정 2026-12-15)
테스트: `cargo test -p popeditor ai::http` — 가짜 서버만. 실제 회사 서버 호출 금지(통합 확인 P30 에서 사용자 승인 때만)
