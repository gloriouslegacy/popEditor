# app/src-tauri/src/ai/http — HTTPS 직접 호출 (ai 하위)
역할: API 키 3사·ChatGPT·OpenRouter 로 HTTPS 직접 호출 — 클라이언트·SSE·방언 4종(Anthropic·OpenAI Responses·Gemini·OpenRouter)·이미지 본문·모델 목록 조회. 회사 API 모양·시간 제한·재시도 규칙이 바뀔 때 수정된다
설계: docs/design/connect.md V-1·V-5·V-8·V-9 · 명세 F12(예외 칸)·F6(오류표) · 발주 분할 docs/nav-drafts/s55-structure.md §6 P7~P14

공개 진입점(ai 안에서만, `mod.rs` 의 pub(crate))
- `run_http(&RunInput, &Conn) -> Result<String, RunError>`(P8 부터) · `models::fetch`(P14) · 가짜 서버(`fake_server`, cfg(test) 전용)

의존
- 나가는 것: reqwest(rustls·json·stream, `default-features = false`)·tokio(rt·time·macros)·render(`image_fit`)·redact·error · ai 의 `conn`(허용 호스트·키 target)
- 금지: tauri·storage·settings, `#[cfg]`(OS 분기), 허용 목록 밖 호스트, 운영 빌드의 `http://`(가짜 서버 테스트만 127.0.0.1 허용)

규칙
- 동기 진입점: 호출마다 current-thread tokio 런타임, 취소는 `tokio::select!` 로 100ms 간격 플래그 확인(1초 안 취소)
- 시간: 연결 10초 → E_NETWORK · 생성 시도마다 180초 · 모델 목록 10초 · 토큰/키 교환·갱신·폐기 15초
- 상한: 생성 모은 텍스트 1MiB + 원시 스트림 16MiB · SSE 이벤트 하나 64KiB · 모델 목록 1MiB·500개(OpenRouter 4MiB·2000개) · 토큰/키 교환 64KiB · 오류 본문 8KiB
- 재시도: 429·503·529 만, 본문 읽기 전 상태일 때 2초·5초 뒤 최대 2회, `Retry-After` 는 min(값, 20)초, 대기도 취소 가능. 스트림 도중 한도 오류는 재시도 없이 E_LIMIT
- 상태 → 코드: 401·403 → E_KEY(키)·E_LOGIN(ChatGPT·OpenRouter) · 429·한도 문자열 → E_LIMIT · DNS·연결·TLS·프록시 → E_NETWORK · 5xx·529·과부하 → E_AI_BUSY · 끝 이벤트 없이 끝남 → E_BAD_RESPONSE · 그 밖 → `<연결> 오류: <원문 첫 줄 500자, 가림>`
- 키는 헤더만(Anthropic `x-api-key`, OpenAI·ChatGPT·OpenRouter `Authorization: Bearer`, Google `x-goog-api-key`). URL·로그·오류 params 에 키·토큰 금지, 보내기 전 redact 등록
- 방언 파일은 순수(요청 본문 만들기·이벤트 해석·오류 분류), 네트워크는 client.rs 만
- 측정 한 줄: `ai: http conn=<id> status=<n> ms=<n> retry=<n> bytes=<n> req=<request-id 앞 8자>`, 재시도 대기 WARN, 최종 실패는 jobs 종단 한 줄(D6-1)

테스트: `cargo test -p popeditor ai::http` — 가짜 HTTP 서버(127.0.0.1, 임의 포트)로 상태 코드·재시도·취소·상한·스트림 끝 검사. 실제 회사 서버 호출 금지(통합 확인 P30 에서 사용자 승인 때만)
