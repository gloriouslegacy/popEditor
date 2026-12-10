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
