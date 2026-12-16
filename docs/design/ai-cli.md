# AI CLI 실측 기록 (C10)

> 측정 2026-12-05 · Linux 개발 머신 · 임시 HOME 으로 실제 자격 증명과 분리 · 원본 출력은 레포 밖(스크래치패드)
> 대상 OS 는 Windows — 명령 이름·종료 코드·문구는 단계 7 Windows 확인 때 다시 본다
> [실측] = 이번에 명령으로 확인 · [모름] = 확인 못 함

## claude (Claude Code 2.1.337) — 로그인 상태에서 전 항목 실측

| 항목 | 결과 |
|---|---|
| 설치 | `claude --version` 종료 0 [실측] |
| 상태 조회 | `claude auth status`(JSON): `loggedIn`·`authMethod`(claude.ai)·`subscriptionType`(max)·`planTier`·`loginExpiresAt`. 네트워크 요청·한도 소모 없음 [실측] |
| 로그인 안 됨 | `-p ping --output-format json` → 종료 1, 2.6s, stdout JSON `is_error:true`·`result:"Not logged in · Please run /login"` [실측] |
| 비대화 실행 | `-p <프롬프트> --output-format json` → 봉투 JSON, 본문 `result`, `total_cost_usd`·`usage`·`duration_ms` [실측] |
| 형식 강제 | `--json-schema '<스키마>'` → 봉투에 `structured_output` 추가, 스키마 준수 [실측] |
| 이미지 | 프롬프트에 파일 경로 + `--add-dir <폴더>` → 권한 질문 없이 읽음, PNG 속 제목 정확히 읽음, 4.2s [실측] |
| 시안 3안 | 11.3s(전체 약 16s), 3안 × 요소 5개. 형식 강제 없이는 `result` 가 코드펜스로 감싸져 옴 [실측] |
| API 키 | `ANTHROPIC_API_KEY`(`--bare` 설명) [실측]. 키 방식일 때 `auth status` 출력 [모름] |
| 타임아웃 옵션 | 없음 → 앱이 프로세스를 끊는다 [실측] |

## codex (@openai/codex 0.174.0, Apache-2.0) — 로그인 안 된 상태만

| 항목 | 결과 |
|---|---|
| 설치 | `codex --version` → `codex-cli 0.174.0`. npm 설치 391MB(플랫폼 바이너리 포함) [실측] |
| 상태 조회 | `codex login status` → 미로그인 종료 1·stdout `Not logged in`, 2.3s [실측]. 로그인 상태 출력·계정 종류 [모름] |
| 비대화 실행 | `codex exec <프롬프트> --json` · 형식 강제 `--output-schema <파일>` · 이미지 `-i <파일>` · `-m` [실측] |
| 로그인 안 됨 실행 | `exec ping` → 재연결 5회 뒤 종료 1, 약 18s, `401 Unauthorized` [실측] — 상태 조회는 `login status` 로 해야 10초 안에 끝남 |
| API 키 | `OPENAI_API_KEY`(`login --with-api-key` 예시) [실측] |

## agy — 공식 배포 경로 못 찾음

- npm 에 google 게시 `agy`·antigravity 패키지 없음(`antigravity` 는 개인 placeholder, 나머지 제3자) [실측]. Antigravity IDE 설치가 `agy` 명령을 넣는지 [모름]
- (옛 참고) 대신 측정한 `gemini`(@google/gemini-cli 0.72.0, Apache-2.0, node ≥20, 96MB):
  - 비대화 `-p`, JSON `-o json`, `-m` [실측] · 형식 강제 옵션 없음 [실측] · 이미지 옵션 없음(프롬프트 경로 처리 [모름])
  - 상태 조회 하위 명령 없음 [실측]
  - 인증 없음 → 종료 41, 4.9s, stderr `Please set an Auth method ... GEMINI_API_KEY, GOOGLE_GENAI_USE_VERTEXAI, GOOGLE_GENAI_USE_GCA` [실측]
  - API 키 `GEMINI_API_KEY`·`GOOGLE_API_KEY`(README) [실측]

## 공통 결론
- 판별은 종료 코드만으로 하지 않는다 — 종료 코드 + 문구(codex exec 1 은 다른 오류와 겹침)
- 형식 강제가 있는 CLI(claude·codex)는 스키마 옵션, 없는 CLI 는 프롬프트 규칙 + 코드펜스 제거 + 형식 오류 1회 재시도(baseline V3)
- 3안 1분(Q1)은 claude 로 충분 [실측], codex·gemini [모름]

## 참고: windforsea/adesk-app 0.7.4 (MIT, Windows 앱, 코드 읽기만·복사 안 함, 2026-12-05)
- 3종을 모두 CLI 로만 부르고 HTTP 직접 호출은 없다. 설치 판별은 PATH(`which`) 다음 고정 폴더(`.exe/.cmd/.bat`) 순서, 버전은 `--version` 출력에서 x.y.z
- agy 는 Antigravity 전용 CLI 다. 공식 설치는 `https://antigravity.google/cli/install`(ps1·sh), Windows 경로는 `%LOCALAPPDATA%\agy\bin`, 상태 폴더는 `~/.gemini/antigravity-cli`. npm 배포가 아니라서 npm 에서 못 찾은 것 [추정]
- 로그인 판별
  - claude: `auth status --json` 의 `loggedIn`. `loginExpiresAt` 이 10일 안이면 안내한다
  - codex: `login status` 종료 0
  - agy: `agy login --status` 종료 0(1 은 로그인 안 됨). ~~`-p` 는 로그아웃 상태에서 브라우저 로그인을 시작해 쓰지 않음(2026-12-15 실측·사용자 확정)~~ → (2026-12-16 실측, agy 1.5.31 이상) `-p`/`--print` 가 값을 받고 stdin 을 읽지 않게 바뀜. 앱은 `--input-format stream-json --output-format stream-json` 로 실행한다 [실측]. 로그아웃 상태에서 stream-json 모드 동작 [모름]
- 실행
  - ~~프롬프트는 stdin 으로 넘긴다(Windows 명령줄 길이 회피). 이미지는 base64 블록(claude·agy) 또는 경로(codex)~~ → (2026-12-16 실측, agy 1.5.31 이상) agy 는 stdin 에 `{"event":"user","message":{"content":"<프롬프트>"}}` 한 줄(JSON 직렬화, 줄바꿈 이스케이프)을 쓴다. 답은 마지막 `{"event":"result","result":{"status":"SUCCESS"|"ERROR","response":…,"error":…}}` 줄, 실패면 종료 코드 1·stderr `error: …` [실측]. 명령줄 길이 한도 없음, 사용자 글은 인자로 가지 않음. 도구 권한 요청 시 동작 [모름]. claude·codex 는 위 그대로
  - agy 사용량: `agy usage` 기본 출력은 탭 표 → 앱은 `agy usage --output-format json`(`command.data.groups[].buckets[]` 의 `window` 5h/weekly·`remaining_fraction`·`reset_time`) [실측 2026-12-16]
  - agy 모델: `agy models` 가 `<id>\t<표시 이름>` 줄(1.5.31 실측 20개 — gemini-4-neon/carbon/hydrogen 각 강도, gemini-pro-orchestrator 3종, claude-opus-5-5·claude-sonnet-5-5 각 강도). `--model <id>`·`--effort none|low|medium|high|xhigh|max` 있음 [실측]. 앱은 목록을 CLI 에서 읽고 기본 `gemini-4-hydrogen-medium`(F2, 2026-12-16 사용자 확정)
  - 타임아웃 600s, 취소하면 자식 프로세스까지 종료. 스키마 강제는 쓰지 않는다
  - 권한 우회 플래그로 돌리는데, 우리는 따르지 않는다(시안 텍스트만 받음)
- 한도 소진 문구: codex `you’ve hit your usage limit`(U+2019), agy `you have exhausted your quota on this model`, claude 는 `rate_limit_event`, API 크레딧은 `credit balance is too low`
- API 키: 앱 전용 환경변수에서 읽어 실행 env 에만 `ANTHROPIC_API_KEY` 로 넣는다. 명령줄 인자로는 넘기지 않는다

## 무료 계정 (2026-12-09 공식 문서 확인, 실제 무료 계정 실행은 안 함)
| 제공자 | 무료 계정으로 CLI | 근거 |
|---|---|---|
| Claude | 불가 | code.claude.com/docs/en/setup "The free claude.ai plan does not include Claude Code access" |
| Codex | 문서끼리 다름 [모름] | help.openai.com 11369540 은 Free·Go 포함. learn.chatgpt.com/docs/pricing 은 Free 에 desktop app 만, CLI 는 Plus 부터 적음 |
| Antigravity | 가능, 한도는 주 단위 갱신 | antigravity.google/pricing $0 플랜에 CLI 포함 |

- Claude 이용 조건(code.claude.com/docs/en/legal-and-compliance): 다른 개발자가 사용자를 대신해 Free·Pro·Max·Ultra 계정 자격으로 요청을 보내는 것은 허용하지 않고, 제품 개발자는 API 키를 쓰라고 한다. 사용자가 수정 안 된 Claude Code 에 자기 구독으로 로그인하는 것은 막지 않는다고도 한다. 앱은 사용자가 직접 설치·로그인한 CLI 를 수정 없이 실행하고 자격 증명을 읽거나 저장하지 않는다. 어느 쪽에 드는지 애매함을 알린 뒤 지금 구조(계정 로그인 기본)로 출시하기로 함(2026-12-09 사용자 확정) → 예외는 Codex 사용량 조회뿐(CLI 가 저장한 토큰을 읽음, F13, 약관 위험을 알린 뒤 2026-12-14 사용자 확정). Claude 사용량은 공식 CLI 로만

## 추가 후보 (2026-12-09 공식 문서 확인, 호출은 안 함)
- **Grok — v0.1.0 다음 버전에 추가(사용자 확정)**: `grok -p <프롬프트> --output-format json`, 인증은 브라우저 로그인 또는 `XAI_API_KEY`, Windows PowerShell·Linux glibc 2.28 이상(docs.x.ai/build). `--always-approve` 는 쓰지 않는다. 상태 조회 명령·이미지 전달·무료 계정 범위·로그인된 출력 [모름]
- DeepSeek(추가 안 함): `deepseek-flash` 가 이미지·JSON 지원, 100만 토큰당 입력 $0.15~0.30·출력 $0.60~1.20. 서버 중국, 처리방침상 입력을 학습에 쓸 수 있음(거부 설정 있음). 전용 CLI 를 찾지 못했고, Claude Code 를 다른 회사 모델로 돌리는 방식은 Anthropic 이 지원하지 않음(code.claude.com/docs/en/llm-gateway)
- OpenRouter·GLM·Kimi·Qwen·Mistral(추가 안 함): HTTP API 직접 연결이 필요해 "CLI 실행만" 규칙을 바꿔야 함

## 단계 4 구현에서 정한 것 (2026-12-05, 메인 결정)
- 오류 분류 문구(ai/claude·codex·agy.rs `classify`): codex 인증은 넓은 `401` 대신 실측 문구 `401 Unauthorized` 로 좁힌다(다른 숫자 오탐 방지). claude 한도는 `rate_limit`·`usage limit`·`credit balance is too low`·`hit your session limit`·`hit your weekly limit`(뒤 둘은 2026-12-14 추가 [추정])만(`limit reached` 는 `context limit reached` 오분류로 뺌). codex 로그인 만료·agy 할당량 문구도 2026-12-14 에 더함 [추정], 목록은 각 파일 `PHRASES` 가 원천
- codex 실행에 `--skip-git-repo-check`(작업 폴더가 git 저장소가 아님) [추정 — 샌드박스 유지 여부 단계 7 확인]
- 실행 격리(메인 결정 2026-12-14): 그전에는 시안을 만들 때마다 프롬프트가 사용자 `~/.claude/projects` 에 대화 기록으로 남고 사용자 훅·전역 안내 파일이 섞였다 [실측]
  - claude: `--no-session-persistence --safe-mode --tools Read --permission-mode dontAsk`. 2.1.346 에서 `--json-schema`·첨부 없음/있음 각 1회 성공, 도구는 Read·StructuredOutput 뿐, 남은 기록 0개 [실측]. `--safe-mode` 를 모르는 옛 CLI 는 E_CLI 로 실패할 수 있다(최소 버전 [모름])
  - codex: `--ephemeral -s read-only` [추정 — 단계 7]
- claude 사용량(2026-12-14): `claude -p "/usage" --output-format json --verbose --no-session-persistence --safe-mode` 가 3초, 토큰 0·턴 0 으로 `usage_report.rate_limits.limits[]` 에 창별 %·초기화 시각을 준다 [실측 2.1.346]. `--verbose` 가 없으면 사람이 읽는 영어 문장(`result`)뿐이다. 문서에 없는 칸이라 바뀔 수 있다(명세 F13)
- E_CLI detail 은 등록부 키까지 가린 뒤 200자로 자른다
- agy 1.5.x 에 `--sandbox`·`--json-schema` 옵션 있음(미사용) [실측 2026-12-16]
- 단계 7 확인 추가: agy 도구 제한 옵션(쓰기·셸 금지) 여부, claude `dontAsk` 에서 Read 가 작업 폴더 밖 파일을 거부하는지, 상속 env 중 키 외 인증 토큰(`ANTHROPIC_AUTH_TOKEN`·`CLAUDE_CODE_OAUTH_TOKEN`·`CODEX_API_KEY` 등) 제거 여부, Windows `.cmd` 셰임의 인자 거부, tmp 가 정션일 때 `clear_tmp` 가 대상을 보존하는지

## AI CLI 실행 때 지우는 env (단계 5 구현, 2026-12-15 부터 `app/src-tauri/src/redact.rs` `SECRET_ENVS` 17개)
- 상속 env 에서 지운 뒤 앱이 정한 값(`env_set`)만 넣는다. 이름 목록(값 없음):
  - 키: `ANTHROPIC_API_KEY`·`OPENAI_API_KEY`·`GEMINI_API_KEY`·`GOOGLE_API_KEY`·`CODEX_API_KEY`
  - 인증 토큰·헤더·프로필: `ANTHROPIC_AUTH_TOKEN`·`ANTHROPIC_CUSTOM_HEADERS`·`ANTHROPIC_PROFILE`·`CODEX_ACCESS_TOKEN`
  - 베이스 URL: `ANTHROPIC_BASE_URL`·`ANTHROPIC_BEDROCK_BASE_URL`·`ANTHROPIC_VERTEX_BASE_URL`·`OPENAI_BASE_URL`
  - 클라우드 전환: `CLAUDE_CODE_USE_BEDROCK`·`CLAUDE_CODE_USE_VERTEX`·`CLAUDE_CODE_USE_FOUNDRY`·`GOOGLE_GENAI_USE_VERTEXAI`
- 지우기 목록의 단일 원천은 `redact::SECRET_ENVS`(17개, 2026-12-15 사용자 확정 한 목록). `ai/exec.rs` `cleared_envs()` = SECRET_ENVS + `PROVIDERS` 키 env(둘 다 17개 안에 포함, 시험 `cleared_envs_equal_secret_envs` 가 고정) — 가짜 CLI 기록·종단 시험도 이 함수를 쓴다. PDF 그리기 자식(`assets/pdf.rs`)도 같은 17개를 지운다
- `CLAUDE_CODE_OAUTH_TOKEN` 은 지우지 않는다(계정 로그인 유지). 위 "단계 7 확인 추가"의 env 제거 질문 중 키·토큰 부분은 이 목록으로 답함

## HTTPS 직접 연결 (단계 5.5, F12 · 구현 `app/src-tauri/src/ai/http/`)
위 "CLI 실행만" 기록은 CLI 쪽 실측이고, 단계 5.5 에서 API 키 3사(Anthropic·OpenAI·Google)와 OpenRouter 는 HTTPS 로 직접 부른다(사용자 확정 2026-12-10, `connect.md` V-1). ~~ChatGPT 직접 연결~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄) — ChatGPT 요금제는 Codex CLI 로만.
- 방언 4종(anthropic·openai Responses·gemini·openrouter chat completions), 스트림(SSE)으로 받음. 호스트는 `ai/conn.rs` 허용 목록만, https 443 만, 리다이렉트 안 따라감
- 키는 헤더로만: Anthropic `x-api-key`, OpenAI·OpenRouter `Authorization: Bearer`, Google `x-goog-api-key`. URL·로그·오류 params·명령줄에 키 없음, 보내기 전 redact 등록. 키 원문은 CLI env 로도 가지 않는다(CLI 는 키 env 없이 실행, 위 지우기 목록 `cleared_envs`)
- 오류 detail: 상태 401·403 → E_KEY(OpenRouter 는 E_LOGIN)·429 → E_LIMIT·연결 실패 → E_NETWORK·5xx·529 → E_AI_BUSY·끝 이벤트 없이 끝남 → E_BAD_RESPONSE. 그 밖은 `<연결> 오류: <첫 줄 500자, 가림>` 이고, 본문이 `{`·`[` 로 시작하면 JSON 의 `error.message` 만 쓴다(없거나 못 읽으면 알 수 없는 오류 문구, 원문 금지 — 메인 결정 2026-12-15)
- 시간·상한: 연결 10초·생성 시도마다 180초·모델 목록 10초·사용량 10초·키 교환 15초 / 생성 글 1MiB·원시 16MiB·모델 목록 1MiB 500개(OpenRouter 4MiB 2000개) — 수치는 limits.json. 재시도는 429·503·529 만 2회
- 응답 모양·일부 오류 코드는 실제 회사 서버 호출 전이라 `[추정 — P30]` 표시가 코드 안내 파일에 있다. 실제 서버 호출은 사용자 승인 때만 [모름]

## 단계 4 60초 측정·속도 진단 (2026-12-09)
조건 [실측]: 개발 Linux 머신, claude 로그인 계정, 3안, 상품 사진 1장 첨부. 측정 도구 `real_cli_bench`(ignore, `POPEDITOR_REAL_CLI=claude`, 시안 저장 `POPEDITOR_BENCH_OUT`).

| 측정 | 설정 | 회차(초) | 성공 | 중앙값 | 판정 |
|---|---|---|---|---|---|
| 첫 측정 | 강도 지정 없음(사용자 CLI 설정 effort high 를 물려받음) | 94.2·123.0·138.1·70.6·126.4 | 5/5 | 123초 | 60초 미달 |
| 재측정 | 기본 = CLI 기본값·낮음(argv 에 `--effort low` 확인) | 38.1·40.1·42.0·31.7·40.3 | 15/15 | 40.1초 | 통과 |

- 진단 14회 [실측]: 시간은 거의 생각(약 58초)+JSON 출력(약 50초)
  - `--effort low` 35~38초(장식 감소·2턴·사진 열어 보지 않음), medium 80~95초
  - 모델 sonnet 40~62초, haiku 58초, 1안 약 60초
  - 사용자 훅·MCP·문서 크기·사진은 영향 없음
- 결정 (2026-12-09 사용자 확정):
  - 제공자별 모델·추론 강도를 사용자가 고른다(설정 기본값 + 생성 폼 이번 요청만). 모델은 고정 목록 + CLI 기본값, 강도 기본 낮음
  - claude: `--model <전체 ID>`(별칭은 사용자 env `ANTHROPIC_DEFAULT_*_MODEL` 로 바뀔 수 있어 금지), `--effort low|medium|high|xhigh|max`
  - codex·agy: 미설치라 단계 7 실측 전까지 CLI 기본값만, 강도 지원 안 함(문서상 codex `-m`·`-c model_reasoning_effort=` 는 [추정])
- 재측정 뒤 관찰:
  - 시안 품질 사용자 확인 "낮음 유지"(2026-12-09)
  - 15안 중 사진 들어간 안 5개 → 이미지 첨부 시 모든 시안에 사진 넣기로 F5 변경(2026-12-09 사용자 확정)
  - 한 안에서 장식 원이 제목을 일부 가림(겹침 경고 없음 — 후보)
- [모름] Windows CLI `--effort` 지원, haiku 가 xhigh/max 를 받는지 → 단계 7
