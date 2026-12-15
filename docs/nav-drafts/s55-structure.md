# 단계 5.5 구조안 + ADR 초안 — F12 AI 직접 연결·상단 탭 줄·큰 설정 창·테마

> 상태: **초안**(architect 2026-12-10). 구현 전 메인 승인 필요. 코드는 읽기만 했다.
> **2026-12-15 ChatGPT 앱 직접 로그인 연결 없앰(명세 F12 첫 줄, 사용자 확정)**: 이 문서 본문의 ChatGPT 연결 전용 설계(갱신 토큰 키링·`ai.chatgpt` 칸·OAuth 127.0.0.1·`settings_ack_notice`·ChatGPT 모델 조회·요금제 줄·첫 안내)는 긋지 않은 줄도 무효. 실제 모양은 코드(ebed06a)·connect.md·docs/nav-drafts/s55-chatgpt-removal.md 가 원천
> 근거: 명세 F12(+F1·F2·F5·F6·F7·F9·F10 연동) · docs/nav-drafts/s55-terms.md · s5-review.md §5·§12 · baseline.md D3·D4·D5·D6·D6-1·D7 · ai-cli.md · ui.md · 모듈 안내 13개 · 코드(`wc -l`, ai/mod.rs·exec.rs·run.rs·overview.rs·keys.rs·settings/mod.rs·store.rs·platform/mod.rs·jobs/commands.rs, Cargo.toml·Cargo.lock)
> 표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준.
> 되돌리기 어려운 결정은 **[되돌리기 어려움]** 으로 표시한다(저장 형식·키링 이름·연결 id).

## 0. 결론
- 새 백엔드 모듈은 없다. HTTP·OAuth·CLI 로그인은 모두 `ai` 안에 넣고, `ai/http/`·`ai/auth/` 하위 폴더로 나눈다. 명령 경계는 `settings`, 브라우저 열기는 `platform`, 이미지 축소는 `crates/render`(순수 함수)가 맡는다. 화면은 `shell` 의 탭 줄과 `features/settings` 확장(설정 창·칩 공용 부품)으로 한다. `features` 새 폴더는 없다.
- 연결 id 는 평평한 문자열 8개다. 기존 `claude`·`codex`·`agy` 는 그대로 쓴다. 그래서 project.json `lastProvider`·jobs 요청 `provider`·`choice.provider` 는 **칸 이름과 형식을 바꾸지 않고** 값만 넓어진다(D5 이전이 공짜) [실측 projects/edit.rs:22 형식 = 소문자·숫자·`-`].
- 되돌리기 어려운 것은 셋이다. settings.json formatVersion 2, 키링 target 이름, 연결 id. 셋 모두 v0.1.0 전이라 지금 정하는 비용이 가장 낮다.
- 가장 비싼 위험: ① OpenRouter 목록 상한 500개가 실측 518개보다 작다(명세대로면 거르기가 늘 실패한다) ② ChatGPT 갱신 토큰 길이와 Windows 2560바이트 상한 [모름] ③ WebKitGTK 의 시스템 밝기 따라가기·맞춤법·클립보드 [모름]. 셋 다 P1 사전 확인에 넣었다.
- 발주는 38건이다(사전 확인 1 + 백엔드 24 + 화면 11 + 통합 확인 1 + 문서 1). 병렬로 묶으면 직렬 경로는 12단계다(§6).

---

## 1. ADR 초안 (V-1 ~ V-10)

### V-1 baseline D7 갱신 — `ai` 안에서만 HTTPS
- **결정**: D7 "AI 연결 경계: CLI 실행만"을 다음으로 바꾼다. "AI 연결은 `ai` 모듈 안에서만 한다. CLI 실행(구독 Claude·Codex·Antigravity)과 HTTPS 직접 호출(ChatGPT·API 키 3사·OpenRouter)을 함께 쓴다. 다른 모듈(jobs·settings·projects…)과 화면은 네트워크를 직접 쓰지 않는다(예외: `update`, 기존)." D4 의 "API 방식 도입 조건"은 충족됐다고 적는다(2026-12-10 사용자 확정).
  - 허용 호스트는 `ai` 안 상수 한 곳(`ai/conn.rs`)에만 둔다: `api.anthropic.com`·`api.openai.com`·`auth.openai.com`·`generativelanguage.googleapis.com`·`openrouter.ai`. 운영 빌드는 `https://` 만 허용한다. 테스트 빌드만 주입한 `http://127.0.0.1:<포트>` 를 쓴다(가짜 서버)
  - 루프백 수신(OAuth 콜백)은 `ai/auth/loopback.rs` 한 곳에서만 한다. 묶는 주소는 127.0.0.1(·::1) 만이다
  - CSP(connect-src)는 바꾸지 않는다. 화면은 HTTP 를 쓰지 않는다
- **대안**: (B) 형제 모듈 `api` 신설 — jobs·settings 가 두 모듈을 알아야 하고 usable 판정이 둘로 갈라진다(s5-review §5 B, 사용자 기각 2026-12-10). (C) 화면 fetch — 키가 웹뷰에 닿는다(보안 규칙 위반) → 기각.
- **이유**: jobs 는 `ai::run::run(&RunInput)` 한 점으로만 실행한다 [실측 s5-review §2]. 이 이음매 뒤에서 전송 방식을 나누면 jobs 흐름(attempts·apply_ops)이 바뀌지 않는다.
- **포기하는 것**: ai 가 커진다(지금 3,733줄 [실측 `wc -l` src/ai/*.rs] → 약 7,500줄 [추정]). 그래서 하위 폴더 2개와 안내 파일 2개가 는다.
- **되돌리기 비용**: 낮음. 문서와 ai 안내 파일의 금지 줄만 바뀐다. 저장 데이터와는 관계없다.

### V-2 연결 모델 — 제공자 × 연결 방식 8종 id 체계 [되돌리기 어려움: id]
- **결정**: 연결(connection) 표를 `ai/conn.rs` 에 **데이터 한 줄 = 연결 하나**로 둔다. id 는 저장(project.json `lastProvider`·settings `order`·`models` 키)되므로 바꾸지 않는다.

| id | 묶음 | 전송 | 짧은 이름 / 전체 이름 | 이미지 | 자동 후보 | 키링 target(V-4) |
|---|---|---|---|---|---|---|
| `claude` | 구독 | CLI `claude` | Claude / Claude 구독 | 예(경로) | 예 | 없음 |
| ~~`chatgpt`~~ | ~~구독~~ | ~~HTTPS OpenAI Responses(Bearer 접근 토큰)~~ | ~~ChatGPT / ChatGPT 구독~~ | ~~예(본문)~~ | ~~예~~ | ~~`popeditor:chatgpt`~~ → 2026-12-15 ChatGPT 연결 없앰: 이 줄 삭제(연결 7종) |
| `codex` | 구독 | CLI `codex` | Codex / Codex 구독 | 예(경로) | 예 | 없음 |
| `agy` | 구독 | CLI `agy` | Antigravity / Antigravity 구독 | 아니오(텍스트) | 예 | 없음 |
| `anthropic` | API 키 | HTTPS Anthropic Messages | Anthropic 키 / Anthropic API 키 | 예(본문) | 아니오 | `popeditor:claude`(옛 이름 유지) |
| `openai` | API 키 | HTTPS OpenAI Responses(키) | OpenAI 키 / OpenAI API 키 | 예(본문) | 아니오 | `popeditor:codex`(옛 이름 유지) |
| `google` | API 키 | HTTPS Gemini generateContent | Google 키 / Google API 키 | 예(본문) | 아니오 | `popeditor:google` |
| `openrouter` | 무료 | HTTPS OpenRouter chat completions | OpenRouter / OpenRouter 무료 | 아니오(텍스트) | 아니오 | `popeditor:openrouter` |

  - 표 순서가 기본 순서다. ~~구독 4개의 기본 우선순위는 claude → chatgpt → codex → agy 다(D5: ChatGPT 는 Claude 다음).~~ → 2026-12-15 ChatGPT 연결 없앰: 구독 3개, claude → codex → agy.
  - 짧은 이름·전체 이름 문구는 `messages.ko.json` `L_CONN_<ID>`·`L_CONN_<ID>_FULL` 에 둔다. 표에는 키 이름만 둔다.
  - 이름 정리: 코드·IPC 의 "provider" 는 이제 "연결 id" 를 뜻한다. 칸 이름(`provider`·`lastProvider`·`choice.provider`)은 바꾸지 않는다. 바꾸면 테스트 수십 곳과 저장 칸 이름이 함께 움직이는데 얻는 것은 이름뿐이다 [제안].
  - **요청 `choice`**: `{provider: <연결 id>, model: string|null, effort: string|null}` — 모양은 그대로다. 생성 요청 `provider` 는 `"auto"` 또는 연결 id 다. 수정 요청 `provider` 는 연결 id 만 받는다(auto 는 화면이 해석, 기존 규칙). `authOverride` 칸은 **없앤다**(D1, 실패 화면 'API 키로 재시도' 삭제). 이벤트 `failed.retryKey` 도 없애고, `retryOther` 는 대상 연결 id 를 담는다.
  - **마지막 사용 연결 값**: project.json `lastProvider` 에 연결 id 를 그대로 쓴다. 형식 검사(소문자·숫자·`-`, 길이 상한)는 그대로 통과하므로 projects·core 는 **바꾸지 않는다** [실측 projects/edit.rs:22]. 모르는 값은 화면이 '사용 불가 → 자동' 규칙(D2)으로 처리한다.
  - **상태 모델**: 구독 카드 상태 9종(F12 표)을 `ai::overview` 가 순수 함수로 계산한다. 입력은 CLI 상태 행(지금의 `StatusRow`)·ChatGPT 토큰 상태·쓰지 않음 목록·로그인 중 표시다. 키 연결 3개와 OpenRouter 는 '키 있음·없음·잠김' 3값이다. 자동 = 우선순위 순 구독 중 `연결됨` 첫 번째. `다른 제공자로 재시도` 대상(D3) = 다음 사용 가능 구독 → `구독이 아닌 방식으로 로그인됨` 카드 → anthropic → openai → google → openrouter.
- **대안**: (B) 2단 키 `{vendor, method}`(예 `{anthropic, apiKey}`) — 저장 칸이 객체가 돼 project.json·jobs 요청 모양이 바뀌고 D5 이전 코드가 필요하다. 얻는 것은 "회사별 묶음"이 타입에 드러난다는 점뿐이다 → 비권장. (C) 새 id 체계(`sub-claude`·`key-anthropic`…) — 옛 id 를 읽는 이전 함수가 필요하다 → 비권장.
- **포기하는 것**: 같은 회사의 구독과 키(claude·anthropic)를 묶는 정보가 id 에 없다. 필요하면 conn 표의 `vendor` 칸으로 얻는다.
- **되돌리기 비용**: **높음**. id 는 사용자 데이터(프로젝트·설정)에 남는다. 새 연결 추가(V3)는 표 한 줄 + 문구 키 + 방언 파일 1개다(§2-3).

### V-3 settings.json formatVersion 2 이전 [되돌리기 어려움]
- **결정 — 모양**:
```
{ "formatVersion": 2,
  "ai": { "order": ["claude","chatgpt","codex","agy"],      // 구독 4개만, 중복 없음
          "disabled": ["agy"],                               // '이 앱에서 쓰지 않음'
          "models": { "<연결 id>": {"model": "…"|null, "effort": "…"|null} },
          "chatgpt": { "clientId": "…"|null, "hostId": "urn:uuid:…", "noticeSeen": false } },
  "general": { "theme": "system"|"dark"|"light", "chatFont": "small"|"medium"|"large",
               "spellcheck": true, "autoUpdate": true } }
```
  - `auth` 칸은 없어진다. 키 연결의 사용 가능 여부는 '키가 키링에 있음'만으로 정한다.
  - F9 마지막 출력 폴더는 단계 6 에서 `output` 칸으로 추가한다(칸 추가라 버전은 그대로).
- **결정 — 읽기**(`settings/migrate.rs`, 순수 함수 `v1_to_v2(Value) -> (PrefsV2, Vec<Warn>)`):
  1. `formatVersion` 만 먼저 읽는다(지금 구조 그대로 [실측 store.rs `Version`]). 1 이면 이전 함수, 2 면 v2 읽기, 3 이상은 지금처럼 "더 새 형식 → 기본값·저장 거부".
  2. v1 `order`(claude·codex·agy 순서)에 `chatgpt` 를 `claude` 바로 뒤에 끼운다. claude 가 없으면 맨 앞에 둔다.
  3. v1 `auth.<id>`: `"account"`·`"apiKey"` 는 버린다. 키는 V-4 의 옛 target 을 그대로 써서 anthropic·openai 키 연결로 보인다. 그 밖 값은 **그 제공자만** 버리고 WARN 한 줄(`settings migrate unknown auth id=<id>`)을 남긴다. 파일 전체를 `.corrupt` 로 보내지 않는다.
  4. v1 `models.{claude,codex,agy}` 는 그대로 옮긴다. 키 연결의 모델은 기본값(그 연결 고정 목록 첫 값)으로 둔다 [추정 — 명세에 없음, 메인 확인].
  5. v2 읽기도 관용으로 한다. 칸마다 문자열로 읽고 정규화한다. 모르는 연결 id 는 버리고, 빠진 구독 id 는 기본 순서대로 뒤에 붙인다. 중복은 첫 번째만 남긴다. `general` 의 모르는 값은 그 칸만 기본값 + WARN. 형식 자체가 깨진 JSON 만 `.corrupt` 로 보낸다(지금 규칙).
- **결정 — 쓰기**: 읽기는 다시 쓰지 않는다(지금 규칙). 첫 저장 때 v1 원본을 `settings.json.bak` 으로 복사한 뒤 v2 를 원자적 쓰기로 쓴다(baseline D5 "쓰기 전환 전 .bak").
- **롤백**: 옛 앱이 v2 파일을 만나면 `Newer(2)` → 기본값·저장 거부가 된다 [실측 store.rs:89]. 파일을 덮지 않으므로 데이터는 잃지 않는다. 사용자가 옛 판을 계속 쓰려면 `.bak` 을 되돌린다(안내 문서 한 줄). 옛 판 읽기 제거(축소)는 v0.2 이후에 다시 본다.
- **대안**: (B) formatVersion 1 유지 + 칸 추가만 — 옛 판이 `auth` 칸 없는 파일을 기본값으로 정규화한 뒤 다음 저장 때 `order` 를 3개로 줄인다. 그러면 ChatGPT 순서를 잃는다. 버전을 올려 옛 판이 아예 쓰지 못하게 막는 편이 안전하다. (C) 엄격 serde 유지 — 값 하나가 늘면 파일 전체를 잃는다(s5-review V-3) → 기각.
- **포기하는 것**: 옛 판으로 롤백하면 설정이 기본값으로 보인다(파일은 남음).
- **되돌리기 비용**: **높음**. v0.1.0 이 이 형식을 처음 배포한다.

### V-4 토큰·키 저장 [되돌리기 어려움: target 이름]
- **결정 — target 이름**: `popeditor:<이름>` 은 그대로다 [실측 keys.rs `target()` · platform `check_cred_target` 은 `popeditor` 접두 검사].
  - Anthropic 키 = `popeditor:claude`, OpenAI 키 = `popeditor:codex` — **옛 이름을 그대로 쓴다**. 이전 코드가 0줄이고, 명세 F12 "옛 apiKey → 그 키를 Anthropic·OpenAI 키 연결로 보임"이 저절로 성립한다. 대응은 conn 표 `key_target` 칸 한 곳에 두고 이유를 한 줄로 적는다.
  - 새로 `popeditor:google`(Google 키), `popeditor:openrouter`(OpenRouter 키), `popeditor:chatgpt`(ChatGPT 갱신 토큰).
  - 테스트 빌드의 무작위 접두(keys.rs `cfg(test)`)는 새 target 에도 적용한다.
- **결정 — 무엇을 어디에**: API 키 3개·OpenRouter 키·ChatGPT **갱신 토큰만** 키링에 둔다. ChatGPT 접근 토큰·ID 토큰은 메모리에만 둔다(사용자 확정 2026-12-10). 발급 client id·host id 는 비밀이 아니므로 settings.json 에 둔다.
- **결정 — 갱신 직렬화·회전**(`ai/auth/tokens.rs`):
  - 상태 `Mutex<Tokens{access: Option<(String, 만료 시각)>}>` + 갱신 전용 `Mutex<()>`(single-flight). `access(now)` = 만료 60초 전이면 갱신 락 → 다시 확인 → 키링에서 갱신 토큰 읽기 → POST → **새 갱신 토큰을 키링에 먼저 쓰고** → 메모리 접근 토큰 교체.
  - `earliest_refresh_at` 이 있으면 그 전에는 갱신하지 않는다.
  - 서버가 회전한 뒤 키링 쓰기가 실패하면 옛 토큰은 이미 무효다. 이때 ERROR(원인 `cred write`) + 카드 `로그인 필요` + E_KEYSTORE 로 처리한다. 막을 방법이 없는 경우라 숨기지 않는다.
  - 호출 중 401 이면 강제 갱신을 1회 하고 1회 재시도한다. 갱신이 `invalid_grant` 면 키링 항목을 지우고 → `로그인 필요` → E_LOGIN.
  - 받은 토큰·키는 받자마자 `redact` 등록부에 등록한다(지금 `keys::load` 와 같음).
- **결정 — 검사**: API 키는 기존 1~512자 그대로다(keys.rs). OpenRouter 키는 교환 응답에서 1~512자·인쇄 가능 ASCII 만 받는다. 갱신 토큰은 1~4096자·인쇄 가능 ASCII 만 받고, 밖이면 E_LOGIN·저장 안 함.
- **결정 — Windows 2560바이트 대비**: 지금 `cred_write` 는 UTF-16 바이트가 2560 을 넘으면 InvalidInput 이다 [실측 platform/mod.rs:93] → 영문 1280자까지. 갱신 토큰은 opaque 문자열로 보통 이보다 짧다고 본다 [추정]. 도입 조건: P1/P30 실측에서 1200자를 넘으면 `popeditor:chatgpt:0`·`:1` 두 항목으로 나눠 쓴다(쓰기 = 둘 다 쓴 뒤 성공, 읽기 = 둘 다 있어야 유효). 지금은 나누지 않는다.
- **결정 — Linux 키링 없음·잠김**: ChatGPT·OpenRouter 로그인은 시작 전에 `cred_status` 로 확인한다. 키링이 없으면 E_KEYSTORE 로 거부하고 브라우저를 열지 않는다(F12). 잠김이면 키 연결·ChatGPT·OpenRouter 를 모두 사용 불가로 둔다(F2 규칙).
- **대안**: (B) 새 이름(`popeditor:key:anthropic` 등) + 시작 때 1회 옮기기 — 이름은 깔끔해지지만 옮기기 실패(잠김·부분 실패) 경로와 테스트가 는다. (C) 토큰 묶음(접근·갱신·ID)을 JSON 한 항목에 — Windows 상한에 걸릴 수 있다(s5-review V-4) → 기각.
- **포기하는 것**: target 이름이 내용과 어긋난다(`popeditor:claude` = Anthropic API 키). 코드 주석 한 줄과 conn 표로 보완한다.
- **되돌리기 비용**: **높음**. 이름을 바꾸면 사용자가 키를 다시 넣거나 다시 로그인해야 한다.

### V-5 HTTP 클라이언트
- **결정**: `reqwest` 0.13(MIT OR Apache-2.0)을 앱 크레이트에 직접 의존으로 넣는다. 이미 tauri·tauri-plugin-updater 경유로 잠금 파일에 있다 [실측 Cargo.lock:3844, 의존: hyper·rustls·rustls-platform-verifier·tokio·futures-util·wasm-streams]. 그래서 새로 내려받는 크레이트는 0개로 본다 [추정 — P1 `cargo tree -i reqwest -e features` 로 확인]. `tokio`(MIT, 잠금 파일에 있음 [실측 Cargo.lock:5193])도 직접 의존으로 `rt`·`time`·`macros` 기능만 넣는다.
  - 실행 모델: ai 는 지금처럼 동기 함수다(호출자는 `spawn_blocking`). `ai/http/client.rs` 가 호출마다 current-thread tokio 런타임을 만들고 그 안에서 async reqwest 를 돈다. 취소는 `tokio::select!` 로 본문 읽기와 100ms 간격 취소 플래그 확인을 겨룬다(1초 안 취소 = F6). ai 는 tauri 를 계속 모른다.
  - TLS 는 rustls + OS 인증서(platform-verifier)다. 회사 프록시는 reqwest 기본 시스템 프록시(env)를 따른다 [추정].
  - **SSE 파싱은 직접 구현한다**(`ai/http/sse.rs`, 약 80줄). 빈 줄로 이벤트를 나누고 `event:`·`data:` 줄을 모은다. 이벤트 하나는 64KiB 를 넘으면 오류다. 크레이트(eventsource-stream 등)는 쓰지 않는다.
- **결정 — 외부 호출 경계**(연결 공통):

| 항목 | 값 |
|---|---|
| 연결 시간 제한 | 10초 → 넘으면 E_NETWORK |
| 전체 시간 | 시도마다 180초(F6). 재시도 대기도 포함. 모델 목록 10초 · 토큰/키 교환·갱신·폐기 15초 [제안] |
| 응답 상한 | 생성: 모은 본문 텍스트 1MiB(명세) + 원시 스트림 바이트 16MiB [제안 — SSE 이벤트 덧붙임 때문에 1MiB 원시 상한은 결과 수십 KB 에서도 넘는다, 메인 확인] · 모델 목록 1MiB·500개(OpenRouter 는 §7 질문 1) · 토큰/키 교환 64KiB · 오류 본문 8KiB |
| 재시도 | 429·503·529 만, 본문을 읽기 시작하기 전 상태 코드일 때 2초·5초 뒤 최대 2회. `Retry-After`(초) 가 있으면 `min(값, 20)` 초. 대기도 취소 가능. 스트림 도중 한도 오류는 재시도 없이 E_LIMIT. 형식 오류 1회 재요청은 지금처럼 jobs `attempts` 몫 |
| 상태 → 코드 | 401·403 → E_KEY(키)·E_LOGIN(ChatGPT·OpenRouter, ChatGPT 는 갱신 1회 뒤) · 429·한도 문자열 → E_LIMIT · DNS·연결·TLS·프록시 → E_NETWORK · 5xx·529·과부하 → E_AI_BUSY · `response.completed`(또는 방언별 끝 이벤트) 없이 끝남 → E_BAD_RESPONSE · 그 밖 → E_CLI 꼴 `<연결> 오류: <원문 첫 줄 500자, 가림>` |
| 인증 의미 | 키·토큰은 헤더에만 싣는다(Anthropic `x-api-key`, OpenAI·ChatGPT·OpenRouter `Authorization: Bearer`, Google `x-goog-api-key`). URL 쿼리에 키를 넣지 않는다 |
| 측정 | 시도마다 한 줄: `ai: http conn=<id> status=<n> ms=<n> retry=<n> bytes=<n> req=<응답 request-id 앞 8자>`(작업 스레드 `[j=]` 상관). 재시도 대기 WARN, 최종 실패는 jobs 종단 한 줄(D6-1) |

- **대안**: (B) `ureq` 3(MIT OR Apache-2.0, 동기) — 모델은 단순해지지만 새 크레이트(ureq·ureq-proto·인증서 묶음)가 늘고, 블로킹 읽기 중 취소가 다음 바이트까지 늦는다. (C) std + rustls 직접 구현 — 길다 → 기각.
- **포기하는 것**: 호출마다 런타임을 만드는 비용이 든다(밀리초 단위, AI 호출 수십 초에 비해 무시) [추정].
- **되돌리기 비용**: 낮음. `client.rs` 한 파일 안의 일이다.

### V-6 OAuth 루프백 (ChatGPT 127.0.0.1 / OpenRouter localhost)
- **결정**:
  - 수신기 `ai/auth/loopback.rs`: std `TcpListener` 를 비차단으로 쓴다(200ms 폴링으로 취소·마감 확인). 요청 줄과 헤더는 8KiB 까지만 읽는다. 지정 경로가 아니면 404 를 주고 계속 기다린다(favicon 등). 지정 경로에 처음 온 요청 하나만 처리하고, 정적 HTML(외부 자원 없음·`Cache-Control: no-store`, 문구 "로그인이 끝났습니다. 앱으로 돌아가세요." 계열 카탈로그 키)을 준 뒤 닫는다. **HTTP 서버 크레이트는 쓰지 않는다**(요청 줄 파싱 직접 구현, 약 60줄).
  - ChatGPT: `127.0.0.1:0` 에 묶어 OS 가 고른 포트로 redirect `http://127.0.0.1:<포트>/auth/callback` 을 쓴다("localhost 대체 금지·포트만 바뀜" [실측 s55-terms]).
  - OpenRouter: `127.0.0.1:0` 에 묶은 뒤 같은 포트로 `[::1]` 도 묶어 본다(실패는 무시). callback 은 `http://localhost:<포트>/callback` 이다. 브라우저가 localhost 를 ::1 로 풀 수 있어서다 [추정]. 127.0.0.1 콜백 허용 여부는 [모름] → P1.
  - PKCE `ai/auth/pkce.rs`: verifier 32바이트 난수(getrandom) → base64url, challenge = SHA-256(sha2, 기존 의존) → base64url. state·nonce 는 각 16바이트 난수. base64 는 `base64` 0.22(MIT OR Apache-2.0, 잠금 파일에 있음 [실측])를 직접 의존으로 쓴다. 이미지 본문 base64·JWT 해독과 같이 쓰므로 직접 구현보다 낫다고 본다.
  - 검사: state 불일치·`code` 없음 → E_LOGIN, 아무것도 저장 안 함. `error=access_denied` → 조용히 `로그인 필요`. ChatGPT 는 ID 토큰의 서명·iss·aud(발급 client id)·exp·nonce 를 검증한다(§7 질문 4). OpenRouter 는 state·code_verifier 만 쓴다.
  - 10분 마감·취소: 세션은 하나만 둔다(전역 1개 [제안], 화면은 다른 로그인 버튼을 끈다). 마감·취소면 수신기를 닫고 `로그인 필요` 로 돌아간다.
  - 포트를 못 열면 E_LOGIN `로그인 창을 열지 못했습니다`(F12).
  - **브라우저 열기**: `platform::open_url(url)` 를 새로 만든다. Windows 는 `ShellExecuteW`(windows-sys `Win32_UI_Shell` 기능 추가)다. `cmd /c start` 는 `&` 해석 문제가 있어 쓰지 않는다. Linux 는 `xdg-open <url>`(`prepare_child` 로 AppImage env 정리, T1.7)이다. 호출 전에 `ai/links.rs` 의 허용 목록(https + 허용 호스트)으로 검사한다. 화면은 URL 을 넘기지 않고 **고정 대상 이름**(`usage`·`install:<연결>`·`source`·`login:<연결>`)만 넘긴다.
- **대안**: (B) tauri-plugin-opener(MIT OR Apache-2.0) — ai 가 tauri 를 모르므로 boot 경유 함수 포인터가 필요하다. 화면 capability 를 열지 않는 조건이면 가능하지만 직접 구현이 짧다(약 30줄). (C) 고정 포트 — 충돌 때 로그인을 못 한다 → 기각.
- **포기하는 것**: ::1 만 쓰는 환경에서 ChatGPT 콜백은 동작하지 않을 수 있다(문서가 127.0.0.1 을 강제함).
- **되돌리기 비용**: 낮음. 저장 데이터와 관계없다.

### V-7 CLI 로그인·로그아웃 프로세스
- **결정**(`ai/auth/cli_login.rs`):
  - 인자는 고정이다: 로그인 claude `auth login`·codex `login`, 로그아웃 claude `auth logout`·codex `logout`. agy 는 단계 7 실측 전까지 버튼 없이 터미널 명령 안내만이다(F12). `다른 계정으로 로그인` = 로그아웃 → 로그인을 한 세션에서 차례로 한다 [제안 — `auth login` 만으로 계정이 바뀌는지 [모름]]. 권한 우회 플래그는 없다(테스트로 고정).
  - env: `exec.rs` 의 상속 env 정리(`KNOWN_KEY_ENVS` 17개 제거, `CLAUDE_CODE_OAUTH_TOKEN` 유지)를 **같은 함수로** 쓴다. exec.rs 의 `configure` 를 `pub(super) fn base_command(program, cwd) -> Command` 로 빼서 공유한다. 키 env 는 넣지 않는다. `BROWSER`·`DISPLAY` 는 그대로 둔다. cwd 는 임시 작업 폴더(workdir)다.
  - 프로세스: stdin 은 파이프로 **열어 둔다**(코드 붙여넣기용). stdout·stderr 는 줄 단위 읽기 스레드 2개가 맡고, 합쳐 64KiB 까지만 보관한다.
  - 주소 읽기: 출력 줄의 토큰 중 `https://` 로 시작하고, 호스트가 그 CLI 허용 목록(claude: `claude.ai`·`claude.com` 정확 일치 [실측 s55-terms 출력], codex: [모름] → P1)에 들고, 4096자 이하인 **첫 번째** 주소만 `url` 이벤트로 보낸다. 아니면 보내지 않는다(화면은 `열기`·`복사` 를 숨김).
  - 코드 넘기기: `settings_login_code(conn, code)` → 1~2048자·공백·제어 문자 없음 검사 → stdin 에 `code\n` 을 쓴다(여러 번 허용). 코드는 로그·오류에 넣지 않는다.
  - 끝: 종료 코드 0 → 그 행만 상태 재확인 → `finished`. 0 아님 → `failed`(카드 `로그인하지 못했습니다` + `다시 시도`). 10분 마감 → `kill_tree` → `로그인 필요`. 취소 → `kill_tree`. 앱 종료(`RunEvent::Exit`) 때 남은 세션도 `kill_tree` 한다.
  - 로그아웃은 30초 마감 [제안] 뒤 상태 재확인이다. 확인창(`이 컴퓨터의 <CLI> 로그인이 풀립니다`)은 화면 몫이다.
  - '브라우저를 띄울 수 없음' 판별은 하지 않는다(F12 가정, claude 는 늘 주소를 출력 [실측]).
- **대안**: (B) 보이는 콘솔·터미널 창 — 사용자가 기각했다(2026-12-10). (C) exec.rs 를 확장해 장기 프로세스를 지원 — exec 는 285줄 [실측]이고 '한 번 실행 후 출력 수집' 계약이라 섞으면 두 계약이 얽힌다 → 분리.
- **포기하는 것**: Windows 에서 CLI 가 파이프 stdin 을 받아들이는지 [모름](단계 7).
- **되돌리기 비용**: 낮음.

### V-8 이미지 축소 (긴 변 2048px)
- **결정**: 순수 함수 `popeditor_render::image_fit(bytes, kind, max_edge) -> Result<(Vec<u8>, kind), FitError>` 를 `crates/render/src/image_fit.rs` 에 둔다. render 는 I/O 없는 크레이트라 테스트하기 쉽다.
  - 디코드: PNG `png`(MIT OR Apache-2.0, 잠금 파일에 있음 [실측 tiny-skia·ico 경유]), JPEG `zune-jpeg`(MIT OR Apache-2.0 OR Zlib, 잠금 파일에 있음 [실측 hayro-syntax 경유]).
  - 디코드 전에 `imagesize` 로 헤더를 보고 픽셀 수 상한(예 1억 픽셀 [제안])을 넘으면 거부한다.
  - 축소는 **직접 구현**한다(면적 평균 박스 필터, RGBA8, 약 50줄). 긴 변이 2048 이하이면 원본 바이트를 그대로 쓴다.
  - 인코드: PNG → PNG(`png`), JPEG → JPEG 품질 85 [제안]. JPEG 인코더 `jpeg-encoder`(MIT OR Apache-2.0 [추정 — P1 확인], 의존 없음)를 새로 넣는다.
  - 호출: `ai/http/image.rs` 가 요청 본문을 만들 때 부른다. 그 뒤 연결별 한도를 검사한다: Anthropic 이미지당 base64 10MB · Google 요청 전체(글+이미지) 20MB · OpenAI·ChatGPT 는 요청 512MB 안 [실측 s55-terms]. 넘으면 E_FILE_SIZE(그 파일 이름)다. 원본(앱 tmp)은 건드리지 않는다.
  - CLI 연결은 지금처럼 경로로 넘기고 축소하지 않는다 [추정 — 명세 문맥상 HTTP 만, 메인 확인].
  - SVG 첨부의 HTTP 연결 전달은 §7 질문 3 이다. 권장은 지금의 텍스트 대체다.
- **의존 변경**: `ai → render`(순수 크레이트) 간선을 baseline D3 표에 더한다. 앱 크레이트는 이미 render 에 의존한다 [실측 Cargo.toml].
- **대안**: (B) `image` 크레이트(MIT OR Apache-2.0, png·jpeg 기능만) — 한 줄 API 지만 의존이 커진다. (C) `fast_image_resize` — 축소만 해 주고 디코드·인코드는 따로라 이득이 적다. (D) jobs → assets 가 사본을 만들어 ai 에 넘기기 — 연결별 한도는 ai 정책인데 jobs 가 알아야 한다 → 비권장.
- **포기하는 것**: 박스 필터는 고급 리샘플러보다 약간 무르다. AI 입력 용도라 충분하다고 본다 [추정].
- **되돌리기 비용**: 낮음.

### V-9 모델 목록 조회·캐시
- **결정**:
  - 고정 목록은 **데이터 파일** `src-tauri/src/ai/catalog.json`(`include_str!`, 줄 수 상한 밖)에 둔다. 연결별 모델 ID·짧은 이름표(Opus·Sonnet…)·지원 강도를 담는다. `ai/catalog.rs` 가 읽고 검증한다(테스트: 모든 ID 가 문자 규칙 통과·짧은 이름 중복 없음). 모델 갱신 = 데이터 파일 한 곳.
  - `ModelChoice` 규칙을 나눈다. **CLI 연결은 지금처럼 고정 목록만** 쓴다(argv 로 가므로 `&'static str` 유지). **HTTP 연결은 `String`** 이다(JSON 본문에만 들어감). 허용 = 고정 목록 ∪ 마지막 조회값이고, 문자 규칙은 1~128자 `[A-Za-z0-9._:/-]`(F12 무결성)이다.
  - 조회(`ai/http/models.rs`): anthropic `GET /v1/models` · openai `GET /v1/models` · google `GET /v1beta/models`(generateContent 지원만 [추정]) · chatgpt `GET /v1/models` 중 `visibility=="list"` · openrouter `GET /api/v1/models` 중 가격이 문자열 `"0"` 이고 `"-1"`(동적 라우터)이 아닌 것 ∩ 고정 무료 목록. 키 연결의 '회사 목록 거르기'는 §7 질문 2.
  - 상한: 10초·1MiB·500개. 넘거나 실패하면 고정 목록 + 회색 안내다. 문자 규칙 밖 ID 는 버린다.
  - **마지막 조회값은 파일에 남긴다**: `models-cache.json`(settings 소유, storage 원자적 쓰기, `{v:1, lists:{<연결>:{at, ids:[..]}}}`, 1MiB 상한). 시작 때 읽는다. 손상이면 지우고 고정 목록으로 간다(버려도 되는 캐시라 되돌리기 쉬움). 이렇게 하면 조회로 고른 모델이 재시작 뒤에도 '목록 안'으로 남는다(T12.25).
  - 조회 시점: 설정 AI 절을 처음 열 때(세션당 연결마다 1회), `다시 확인`, 키 저장·로그인 직후. 앱 시작 때는 조회하지 않는다(ChatGPT 갱신 토큰 회전을 줄임).
  - 강도: 고정 표에 있는 모델만 지원 강도를 보인다. 조회로 더해진 모델은 `지원 안 함` 이다.
- **대안**: (B) 메모리 캐시만 — 재시작 뒤 첫 조회 전에는 저장된 조회 모델이 '목록 밖'이 되어 기본값으로 실행된다. T12.25 를 지키려면 시작 때 조회가 필요하고, 그러면 매 실행 네트워크 4회와 ChatGPT 회전이 생긴다 → 비권장. (C) settings.json 에 목록 저장 — 파일 상한 64KiB [실측 store.rs:23] 에 걸린다 → 기각.
- **포기하는 것**: 캐시 파일 하나가 는다(D5 소유 목록에 추가).
- **되돌리기 비용**: 낮음(캐시는 지워도 된다).

### V-10 화면 — 상단 탭 줄·큰 설정 창·테마·연결 칩
- **상단 탭 줄(shell)**: `Sidebar.tsx`·`Sidebar.module.css`·`Sidebar.test.tsx` 를 지우고 `TopNav.tsx`(+css·test)로 바꾼다. 왼쪽 6개는 아이콘+이름, 오른쪽 끝은 설정이다. 현재 화면은 `aria-current`·강조 배경이다. 메뉴 접기와 localStorage `pe_menu` 는 없앤다. 남은 키는 읽지 않는다(지울 필요 없음). 등록표 `screens.ts` 는 그대로다. 설정은 지금처럼 화면 전환이 아니라 창(오버레이)이다.
- **큰 설정 창(features/settings 확장, 새 feature 없음)**: 목업이 `#veil` + `#settings` 오버레이 구조다 [실측 prototype/settings-ai.html id]. 그래서 **앱 창 안 큰 모달**로 한다(별도 OS 창 아님).
  - 새 파일: `SettingsWindow.tsx`(왼쪽 절 목록 AI·일반·정보, 포커스 가두기, Esc) · `AiSection.tsx`(구독·API 키·무료 묶음) · `SubCard.tsx`(구독 카드 9상태·로그인/취소/코드 붙여넣기/로그아웃/쓰지 않기/우선순위) · `KeyCard.tsx`(키 3개) · `FreeCard.tsx`(OpenRouter) · `GeneralSection.tsx` · `AboutSection.tsx` · `loginStore.ts`(로그인 세션 Channel 상태) · `generalStore.ts`.
  - 지울 파일: `SettingsDialog.tsx`·`ProviderRow.tsx`.
  - `스킬` 절은 §7 질문 7.
- **테마**: `ui/tokens.css` 에 `:root[data-theme="light"]` 값 한 벌(ui.md 표)을 더한다. `[data-theme="system"]` 은 `@media (prefers-color-scheme: light)` 로 라이트 값을 쓴다. `shell` 의 새 훅 `useGeneralAttrs`(AppFrame 이 부름)가 `<html>` 에 `data-theme`·`--chat-font`(13/14/16px)를 단다.
  - OS 제목줄 색은 백엔드가 맞춘다. boot 가 창을 만들 때(`create:false` 뒤 생성 [실측 src-tauri 안내]) settings 의 테마로 `theme(Some(Dark|Light)|None)` 을 준다. `settings_set_general` 이 `window.set_theme` 를 부른다. **화면 capability 는 늘리지 않는다.**
  - WebKitGTK 가 시스템 밝기를 `prefers-color-scheme` 로 넘기는지, 바뀔 때 바로 따라가는지는 [모름] → P1. 안 되면 대안이 있다. Rust `WindowEvent::ThemeChanged` → 이벤트 → ipc `onThemeChanged` → `data-theme-os` 속성.
- **맞춤법**: 편집기 대화 입력칸(`ChatPane` textarea)에 `spellCheck={general.spellcheck}` 를 단다. WebKitGTK 사전 [모름] → P1. 안 되면 켬이어도 아무 일이 없다(오류 없음).
- **연결·모델 칩 공용 부품**: `features/settings` 에 `ConnChip.tsx`(칩 `<짧은 이름 또는 자동> · <모델 짧은 이름> ⌃`) · `ConnPopover.tsx`(묶음·모델 줄·추론 강도 버튼 줄·안내 문구·`모델 관리…`) · `connChoice.ts`(순수: 쓸 수 있는 연결 묶음, 자동 대상, 기본값, 이번 요청 choice) · ~~`PlanUsageLine.tsx`(`ChatGPT 요금제 사용 중 · 사용량 관리`) · `ChatgptNotice.tsx`(첫 사용 안내 1회)~~(→ 2026-12-15 ChatGPT 연결 없앰: 둘 다 만들지 않음)를 index 로 공개한다. generate·editor 는 이것만 쓴다.
  - 지울 파일: `ProviderField.tsx`·`ModelEffortField.tsx`·`Fields.module.css`, editor `ModelChip.tsx`.
  - 위치 근거: F2/F12 표시 소유자가 settings 다(s5-review V-7 결정, 2026-12-10 이행 [실측 커밋 9ad7613]).
- **대안**: (B) 설정을 shell 의 화면 하나로(등록표 항목) — 작업 화면을 떠나야 해 생성 진행 중 설정 확인이 어렵다. (C) 별도 Tauri 창 — 창 capability·상태 동기화가 필요하다 → 기각. (D) 칩을 새 feature `features/conn` 으로 — settings 와 같은 상태(`useAiOverview`)를 써서 순환 위험이 생긴다 → 비권장.
- **포기하는 것**: features/settings 가 이 단계에서 가장 큰 feature 가 된다(약 2,000줄 [추정]). 하위 폴더 분할은 도입 조건(파일 25개 초과)으로 둔다.
- **되돌리기 비용**: 낮음(화면).

---

## 2. 모듈 경계·의존 방향 변경

### 2-1. 경계를 바꾸는 곳 (baseline·structure 갱신 필요) ★
| # | 바뀌는 것 | 지금 | 바뀐 뒤 | 갱신 문서 |
|---|---|---|---|---|
| B1 | ai 의 외부 I/O | CLI 프로세스만, HTTP 금지 [실측 ai 안내] | + HTTPS·루프백 수신(ai/http·ai/auth 안에서만) | baseline D7·D3 ai 행, ai 안내 금지 줄 |
| B2 | ai 의존 | platform·redact·error·chrono | + render(image_fit)·reqwest·tokio·base64·(ring, §7-4) | baseline D3 표, structure.md ai 줄 |
| B3 | settings 역할 | settings.json + settings_* | + 로그인 세션 명령·모델 캐시 파일·링크 열기·일반 항목 | settings 안내, D5 소유 목록(`models-cache.json`) |
| B4 | platform | 자격 증명·프로세스·폴더 | + `open_url` | platform 함수 목록 |
| B5 | boot | 창 생성 | + 창 테마(settings 읽기 — boot 는 이미 SettingsStore 를 manage [실측]) | src-tauri 안내 |
| B6 | shell | 사이드바·접기·localStorage | 상단 탭 줄, localStorage 없음 | shell 안내, ui.md 왼쪽 메뉴 줄 삭제 |
| B7 | jobs | `authOverride`·`retryKey` | 없앰, provider = 연결 id | jobs 안내, ipc 안내 |
| B8 | ai 폴더 구조 | 평평한 17파일 [실측] | `ai/http/`·`ai/auth/` 하위 폴더(안내 파일 각 1개, §9) | ai 안내 + 새 안내 2개 |

- 새 가로 의존(기능 모듈끼리)은 **0** 이다. jobs → settings(읽기)는 그대로다. projects·core 는 바꾸지 않는다.
- 화면 의존 방향 `shell → features → (ipc, ui, canvas, domain)` 은 그대로다. editor·generate → settings(index) 간선이 늘어난다(이미 있는 방향).

### 2-2. 새 파일·바뀌는 파일과 줄 예산 (상한 350, 테스트 500)
백엔드 (`src-tauri/src`)
| 파일 | 새/변경 | 예상 줄 | 무엇이 바뀔 때 수정되나 |
|---|---|---|---|
| ai/conn.rs | 새 | 150 | 연결 추가·이름·전송·허용 호스트 |
| ai/catalog.json · ai/catalog.rs | 새 | 데이터 · 120 | 고정 모델 목록·짧은 이름·강도 |
| ai/model.rs | 변경 244 [실측] | 260 | 모델 검사 규칙(CLI 고정·HTTP 문자열) |
| ai/overview.rs | 다시 씀 272 [실측] | 300(테스트 → overview_tests.rs) | 상태 9종·자동·재시도 대상 규칙 |
| ai/status.rs | 분리 463 [실측] → 250 + status_tests.rs | 250 | CLI 상태 판별 |
| ai/run.rs | 변경 278 [실측] | 300 | 전송 분기(CLI·HTTP) |
| ai/exec.rs | 변경 285 [실측] | 290 | `base_command` 공유 |
| ai/keys.rs | 변경 196 [실측] | 220 | 키 연결 id·target 대응 |
| ai/links.rs | 새 | 80 | 열 수 있는 고정 주소·호스트 허용 목록 |
| ai/http/mod.rs | 새 | 60 | 재수출 |
| ai/http/client.rs | 새 | 300 | 시간 제한·상한·재시도·상태 분류·취소 |
| ai/http/sse.rs | 새 | 120 | SSE 형식 |
| ai/http/run.rs | 새 | 200 | RunInput → 방언 → payload |
| ai/http/anthropic.rs · openai.rs · gemini.rs · openrouter.rs | 새 | 각 180~250 | 그 회사 요청·응답·오류 모양 |
| ai/http/image.rs | 새 | 120 | 연결별 이미지 한도·본문 조립 |
| ai/http/models.rs | 새 | 250 | 목록 조회·거르기·문자 규칙 |
| ai/http/fake_server.rs | 새(cfg test) | 200 | 가짜 서버 시나리오 |
| ai/auth/mod.rs | 새 | 60 | 재수출·세션 하나 규칙 |
| ai/auth/loopback.rs | 새 | 220 | 콜백 수신 |
| ai/auth/pkce.rs | 새 | 80 | PKCE·state·nonce |
| ~~ai/auth/chatgpt.rs~~ | ~~새~~ | ~~300~~ | ~~등록·인가 주소·교환·폐기~~ → 2026-12-15 ChatGPT 연결 없앰: 만들지 않음(제거됨) |
| ai/auth/jwt.rs | 새 | 150 | ID 토큰 해독·검증 |
| ai/auth/tokens.rs | 새 | 250 | 접근 토큰 메모리·갱신 직렬화·회전 |
| ai/auth/openrouter.rs | 새 | 150 | PKCE 키 교환 |
| ai/auth/cli_login.rs | 새 | 300 | CLI 로그인 프로세스·주소 읽기·코드 |
| settings/mod.rs | 변경 154 [실측] | 250 | Prefs v2 타입 |
| settings/store.rs | 변경 189 [실측] | 250 | 읽기·쓰기·.bak |
| settings/migrate.rs | 새 | 150 | v1→v2 |
| settings/general.rs | 새 | 100 | 일반 항목 정규화 |
| settings/dto.rs | 다시 씀 96 [실측] | 220 | 화면 응답 모양 |
| settings/commands.rs | 변경 292 [실측] | 300 | 기존 키·순서 명령(set_auth 삭제로 줄어듦) |
| settings/conn_commands.rs | 새 | 150 | 쓰지 않기·순서 v2 |
| settings/login_commands.rs | 새 | 300 | 로그인 세션 명령·Channel |
| settings/model_commands.rs | 변경 33 [실측] | 150 | 모델 저장·조회 명령 |
| settings/model_cache.rs | 새 | 150 | 캐시 파일 |
| settings/general_commands.rs | 새 | 120 | 일반 항목·창 테마 |
| platform/mod.rs · windows.rs · other.rs | 변경 309·168·300 [실측] | +20·+30·+20 | 브라우저 열기 |
| jobs/select.rs | 변경 319 [실측] | 330 | 자동·재시도 대상 |
| jobs/commands.rs · commands_edit.rs · events.rs · lifecycle.rs | 변경 | −10 각 | authOverride·retryKey 삭제 |
| lib.rs | 변경 262 [실측] | 300 | 명령·상태 등록·창 테마 |
| crates/render/src/image_fit.rs | 새 | 220 | 이미지 축소 방식 |

- 넘칠 위험: `platform/mod.rs` 309 + `platform/other.rs` 300 [실측]. open_url 은 각 20~30줄이라 넘지 않는다고 본다 [추정]. 넘으면 `platform/open.rs` 로 뺀다. `settings/commands_tests.rs` 471 [실측] — **새 테스트를 더하지 않는다**(conn_tests·login_tests·general_tests 새 파일). `ai/run.rs` 는 분기만 넣고 HTTP 경로는 `ai/http/run.rs` 에 둔다.

화면 (`src`)
| 파일 | 새/변경 | 예상 줄 | 무엇이 바뀔 때 수정되나 |
|---|---|---|---|
| shell/TopNav.tsx(+css·test) | 새 | 70 / 60 css | 탭 줄 모양 |
| shell/AppFrame.tsx | 변경 113 [실측] | 130 | 껍데기 조립·일반 항목 적용 |
| shell/useGeneralAttrs.ts | 새 | 40 | 테마·글자 크기 속성 |
| ui/tokens.css | 변경 44 [실측] | 90 | 색 값 |
| ipc/settings.ts | 다시 씀 59 [실측] | 200 | 설정 명령 모양 |
| ipc/jobs.ts | 변경 86 | 80 | 실패 이벤트 칸 |
| features/settings/SettingsWindow.tsx(+css) | 새 | 120 / 150 | 설정 창 틀 |
| features/settings/AiSection.tsx · SubCard.tsx · KeyCard.tsx · FreeCard.tsx | 새 | 100 · 280 · 200 · 150 | 연결 카드 |
| features/settings/GeneralSection.tsx · AboutSection.tsx | 새 | 120 · 90 | 일반·정보 |
| features/settings/aiStore.ts | 변경 120 [실측] | 250 | 설정 상태·동작 |
| features/settings/loginStore.ts · generalStore.ts | 새 | 150 · 80 | 로그인 세션 / 일반 항목 상태 |
| features/settings/ConnChip.tsx · ConnPopover.tsx · connChoice.ts · Chip.module.css | 새 | 80 · 250 · 150 · 200 | 칩·팝업 |
| ~~features/settings/PlanUsageLine.tsx · ChatgptNotice.tsx~~ | ~~새~~ | ~~40 · 60~~ | ~~ChatGPT 화면 지침~~ → 2026-12-15 ChatGPT 연결 없앰: 만들지 않음 |
| features/settings/ConnBadge.tsx | 변경 50 | 70 | ~~배지 4점~~ → 2026-12-15 ChatGPT 연결 없앰: 배지 3점 |
| features/generate/GenerateForm.tsx · generateDraft.ts · FailPanel.tsx | 변경 183·45·63 [실측] | 170·50·90 | 생성 폼 칩·실패 버튼 |
| features/editor/ChatPane.tsx · ChatColumn.tsx | 변경 192·110 [실측] | 200·120 | 칩·맞춤법·~~요금제 줄~~(→ 2026-12-15 ChatGPT 연결 없앰) |

- `features/settings` 는 파일 약 25개가 된다. 도입 조건: 30개를 넘으면 `cards/`·`chip/` 하위 폴더로 나눈다(각 안내 파일).

### 2-3. 변경 축(V)별 '새 종류 하나 추가 시 수정 파일 수' — 5.5 뒤
- V3 새 HTTP 연결(예: 다른 API 키 회사): `ai/conn.rs` 1줄 + `ai/catalog.json` + `ai/http/<방언>.rs`(새 방언이면) + `messages.ko.json` 문구 키 = **ai 1모듈 + 공유 데이터** [제안]. 화면은 `AiOverview` 를 표시만 하므로 0이다(KeyCard 는 키 연결 목록을 반복).
- V3 새 CLI 구독: 지금과 같다(`ai/<id>.rs`·mod.rs·catalog.json·문구) + `cli_login.rs` 의 인자·호스트 표 1줄.
- 화면 테마 추가: tokens.css + general 정규화 값 1개 + GeneralSection 선택지.

---

## 3. 공개 명령 목록 변경 (IPC, 같은 릴리스 안 계약 — 호환 기간 없음)
| 명령 | 상태 | 요청 | 응답 / 이벤트 |
|---|---|---|---|
| `settings_get` | 모양 변경 | — | `AiOverview{badge, dots[4], subs[{id, state(9종), plan?, enabled, order, loginBusy}], keys[{id, key:none|last4|locked}], free{id, connected, locked}, conns[{id, group, short, usable, models[{id, short?}], efforts[]}], choiceDefaults{<id>:{model, effort}}, chatgpt{noticeSeen}, keyLocked}` + `general{theme, chatFont, spellcheck, autoUpdate}` |
| `settings_recheck` | 유지 | — | `AiOverview`(+ 모델 조회 트리거) |
| `settings_set_order` | 값 변경 | `order: string[4]`(구독 id, 중복·누락 E_FORMAT) | `AiOverview` |
| `settings_set_enabled` | 새 | `provider, enabled: bool`(구독만) | `AiOverview` |
| `settings_set_auth` | **삭제** | — | — |
| `settings_save_key` · `settings_delete_key` | 값 변경 | `provider: anthropic|openai|google`, `key` | `AiOverview` |
| `settings_unlock_keys` | 유지 | — | `AiOverview` |
| `settings_set_model` | 값 변경 | `provider: <연결 id>, model|null, effort|null` | `AiOverview` |
| `settings_refresh_models` | 새 | `provider` | `AiOverview` |
| `settings_login` | 새 | `provider: claude|codex|chatgpt|openrouter, switchAccount: bool, onEvent: Channel` | 즉시 `()`. 이벤트 `started` → `url{url}`(CLI, 허용 호스트만) → `finished{overview}` / `failed{code, params}` / `cancelled` / `timedOut` |
| `settings_login_cancel` | 새 | `provider` | `()` |
| `settings_login_code` | 새 | `provider: claude|codex, code` | `()`(1~2048자·공백 없음, 밖이면 E_FORMAT) |
| `settings_logout` | 새 | `provider`(CLI = CLI 로그아웃, chatgpt = 폐기+키링 삭제, openrouter = 키링 삭제) | `AiOverview` |
| `settings_ack_notice` | 새 | `notice: "chatgptFirstUse"` | `()` |
| `settings_set_general` | 새 | `{theme, chatFont, spellcheck, autoUpdate}`(목록 밖 E_FORMAT) | `General`(+ 창 테마 적용) |
| `settings_open_link` | 새 | `target: "usage"|"source"|"install:<연결>"|"login:<연결>"` | `()`(모르는 대상 E_FORMAT, 화면은 URL 을 넘기지 않음) |
| `jobs_generate` | 값 변경 | `provider: "auto"|<연결 id>`, `choice?`, **`authOverride` 삭제** | `failed{code, params, retryOther: <연결 id>|null}`(**`retryKey` 삭제**) |
| `jobs_edit` | 값 변경 | `provider: <연결 id>`(auto 불가 유지), **`authOverride` 삭제** | `edited{provider,…}` 그대로 |
| `update_check` | 유지 | — | `지금 확인` 이 그대로 부른다. 자동 확인은 shell 이 `general.autoUpdate` 를 보고 부를지 정한다(update 모듈은 settings 를 모름 — 지금 규칙) |

- 키·토큰을 화면으로 내려보내는 명령은 없다. `url` 이벤트는 CLI 가 출력한 공개 인가 주소뿐이다(state 포함 [추정 — 비밀 아님, CSRF 값]).
- 명령 수가 15개를 훨씬 넘는다. baseline D1 의 자동 생성(tauri-specta) 도입 조건은 이미 충족돼 있다. 이번 단계에는 넣지 않고 **도입 조건을 "TS/Rust 타입 불일치 결함 1건"으로 좁힌다** [제안].

---

## 4. 데이터 소유권 추가 (D5)
- `settings.json`(v2) · `settings.json.bak`(v1 원본, 첫 v2 저장 때) · `models-cache.json`(버려도 됨) — 모두 settings 소유.
- 키링 `popeditor:{claude,codex,google,openrouter,chatgpt}` — 쓰기·삭제는 ai(keys·tokens), 명령 경계는 settings.
- project.json `lastProvider` — 형식 불변, 값 = 연결 id.

---

## 5. 대안 설계 (구조 전체)
| 안 | 얻는 것 | 포기하는 것 | 판정 |
|---|---|---|---|
| **A(권장) — 위 구조**: ai 안 http/auth 하위 폴더, settings 명령 경계, 연결 id 평평 | jobs·projects·core 불변, 새 가로 의존 0, D5 이전 공짜 | ai·settings·features/settings 가 크게 자람, 하위 폴더 안내 파일 2개 | 권장 |
| B — ai 평평 유지(접두 `http_*`·`oauth_*`) | 안내 파일 수 그대로 | ai 파일 약 40개 → 안내 30줄에 파일 표가 들어가지 않음, 탐색 비용 | 비권장 |
| C — 로그인 명령을 새 백엔드 모듈 `connect` 로 | settings 가 'settings.json' 역할에 머묾 | connect → settings(client id 쓰기) 새 가로 의존 + D3 절 추가, 명령 경계가 둘로 갈림 | 비권장 |
| D — 연결 2단 키 `{vendor, method}` | 타입이 회사·방식을 드러냄 | project.json·jobs 요청 모양 변경, 이전 코드 필요 | 비권장 |

---

## 6. 구현 발주 분할안 (P1~P25 · F1~F10(F7 은 a·b) · P30 · P31 = 38건)
전제(모든 발주 Note): 주석 처리한 코드·안 쓰는 코드·불필요한 주석을 남기지 않는다(2026-12-10). 바꾼 기능의 옛 코드(예 `authOverride`)는 같은 발주에서 지운다. 참고한 외부 앱 이름·출처를 코드·문서에 쓰지 않는다. 새 크레이트 라이선스는 Cargo.toml 주석이 아니라 설계 문서(docs/design/connect.md) 의존 표에 적는다(메인 결정 2026-12-10). 파일 수는 '수정·새 파일' 기준이다. 대체로 지우는 파일은 별도로 표시한다(§7 메인 결정 M3).

| P | 내용 | 수정·새 파일(≤5) | 완료 기준(T) | 선행 | 역할 |
|---|---|---|---|---|---|
| P1 | **완료**(2026-12-15 대조, 커밋 bd6a4e5) — **사전 확인**(코드 없음): ① `cargo tree -i reqwest -e features`·`jpeg-encoder` 라이선스·의존 수, ring 사용 경로 ② OpenAI discovery 문서 주소·endpoint(authorize·token·revocation·jwks)·ID 토큰 alg, preview 제한·한국어 버튼 표기 허용 ③ OpenRouter 127.0.0.1 콜백(문서) ④ 방언별 SSE 끝 이벤트·구조화 출력 칸(Anthropic·OpenAI Responses·Gemini·OpenRouter) ⑤ codex `login` TTY 없이 동작·출력 주소 호스트(격리 HOME, 설치·실행은 사용자 승인) ⑥ Ubuntu 24.04 WebKitGTK: `prefers-color-scheme` 와 OS 변경 즉시 반영, textarea 맞춤법, `navigator.clipboard.writeText` ⑦ **Windows 자격 증명 크기 실측은 단계 7 로 미룬다(권장)** — 대신 P30 에서 Linux 실제 로그인으로 갱신 토큰 길이를 잰다 | (없음 — 결과를 메인이 s55-terms.md 에 기록) | §8 [모름] 목록 답 | — | runner(+사용자 승인 항목) |
| P2 | `ai/status.rs` 인라인 테스트 → `status_tests.rs` 이동(동작 불변) — **완료**(2026-12-15 대조, ai/status_tests.rs 이동 확인) | ai/status.rs · ai/status_tests.rs | `cargo test ai::` 통과·줄 수 ≤350 | — | implementer(medium) |
| P3 | 연결 표·카탈로그 데이터 — **완료**(2026-12-15 대조, conn.rs·catalog.json·catalog.rs 존재, 이후 ChatGPT 제거로 7종, 커밋 ebed06a) | ai/conn.rs · ai/catalog.json · ai/catalog.rs · ai/mod.rs · ai/model.rs | 8종 id·묶음·이름 키·이미지·키 target·허용 호스트 표 테스트, 카탈로그 문자 규칙·짧은 이름 테스트, 기존 T2.9 통과 | P1 | implementer |
| P4 | 상태 9종·자동·재시도 대상(순수) — **완료**(2026-12-15 대조, 6e91060 · T12.21·T12.22 는 overview_tests.rs `t12_21_t12_22_retry_target_order_and_none`·`t12_22_not_subscription_login_is_direct_only`) | ai/overview.rs · ai/overview_tests.rs · ai/keys.rs | T12.1·T12.13(백엔드)·T12.21·T12.22·T12.16(판정) | P2·P3 | implementer |
| P5 | settings v2 형식·이전 — **완료**(2026-12-15 대조, 커밋 6e91060, 이후 ChatGPT 칸 버림 ebed06a) | settings/mod.rs · settings/store.rs · settings/migrate.rs · settings/general.rs · settings/store_tests.rs | T12.9·T12.23·T12.24(저장·기본값)·T12.25(파일 왕복), .bak, 모르는 값 WARN | P3 | implementer |
| P6 | dto v2·순서·쓰지 않기·키 명령 값 변경·set_auth 삭제 — **완료**(P6a 53e46f7, P6b b157a71·2551215·6fd8920, 2026-12-10) | settings/dto.rs · settings/commands.rs · settings/conn_commands.rs · settings/conn_tests.rs · lib.rs | T12.25·T12.26(순서·쓰지 않기·키)·T2.3·T2.7·T2.8 유지 | P4·P5 | implementer |
| P7 | HTTP 클라이언트 핵심 + 가짜 서버 + E_NETWORK·E_AI_BUSY 문구 — **완료**(2026-12-15 대조, 커밋 53e46f7·cd1733b) | Cargo.toml · ai/http/mod.rs · ai/http/client.rs · ai/http/fake_server.rs · shared/messages.ko.json | T12.2·T12.3·T12.18(상태 코드 단위), 취소 1초, 연결 10초, 상한 | P1·P3 | implementer |
| P8 | SSE + Anthropic 방언 + HTTP 실행 경로 + run 분기 — **완료**(P8a 68ebac1, P8b·P8c 2026-12-10: jobs 실행 대상 = `ai::run::runnable`, 방언 판정 `http::run::supported`) | ai/http/sse.rs · ai/http/anthropic.rs · ai/http/run.rs · ai/run.rs · ai/http/anthropic_tests.rs | anthropic 연결 가짜 서버 생성 성공·T12.17·T12.19 | P7 | implementer |
| P9 | OpenAI Responses 방언(키·ChatGPT 모드 플래그: system 금지·store false·금지 칸) — **완료**(2026-12-10, openai 만 방언 표에, 키 모드도 store false — 사용자 확정, ChatGPT 차이는 P21) | ai/http/openai.rs · ai/http/openai_tests.rs · ai/http/run.rs | openai 가짜 서버 성공·`response.completed` 없이 끝남 → E_BAD_RESPONSE·스트림 도중 한도 | P8 | implementer |
| P10 | Gemini 방언 — **완료**(2026-12-10, generateContent 스트리밍·STOP 만 성공·모델 ID 허용 문자 `[A-Za-z0-9._-]` 밖은 요청 없이 거부) | ai/http/gemini.rs · ai/http/gemini_tests.rs · ai/http/run.rs | google 가짜 서버 성공·오류 분류 | P8 | implementer |
| P11 | OpenRouter 방언(chat completions, 이미지 → 텍스트 대체) — **완료**(2026-12-10, `[DONE]`+finish_reason stop, run.rs 공용 `collect`. 키 없는 직접 선택 글자 `API 키 없음` 은 P19 에서 로그인 문구로) | ai/http/openrouter.rs · ai/http/openrouter_tests.rs · ai/http/run.rs | openrouter 가짜 서버 성공·T12.14(텍스트 대체) | P8 | implementer |
| P12 | 이미지 축소 순수 함수 — **완료**(c20ddbd) | crates/render/Cargo.toml · crates/render/src/image_fit.rs · crates/render/src/lib.rs · crates/render/tests/image_fit.rs | 긴 변 2048·작으면 원본·픽셀 상한 거부·PNG/JPEG 왕복 | P1 | implementer |
| P13 | 이미지 본문·연결별 한도 | ai/http/image.rs · ai/http/run.rs · ai/http/image_tests.rs | T12.14(지원 3사·ChatGPT 본문, 한도 초과 E_FILE_SIZE) | P9·P10·P12 | implementer | · **완료**(2026-12-10, P13a 조각·한도 99ef76c · P13c 본문 320e42c · P13b 실제 전송·SVG 글 설명·E_FILE_SIZE·E_FILE_BROKEN c51d0bf. 픽셀 초과 전용 문구·손상 파일 재시도 숨김은 후속, 사용자 확정)
| P14 | 모델 조회·캐시·조회 명령 | ai/http/models.rs · settings/model_cache.rs · settings/model_commands.rs · ai/model.rs · lib.rs | T12.6(거르기)·T12.7·T12.26(모델 ID 규칙)·재시작 뒤 조회 모델 유지 | P6·P11 | implementer | · **완료**(2026-12-15, P14-0 한계값 909a397 · P14a 조회 2f5221b·6d5d67c · P14b 등록부 0d07ee9 · P14c 캐시 8f5332a·835538e · P14d 명령 f470269·fc8a85d·f1d6caa · P14e ipc e85fe8d. 화면 호출 시점·회색 안내는 F6·F7b 화면 발주 Note, 조회 모델 강도는 HTTP 강도 발주, ChatGPT 조회는 P21)
| P15 | 브라우저 열기 + 링크 허용 목록 — **완료**(2026-12-15 대조, 커밋 1ded2d5) | platform/mod.rs · platform/windows.rs · platform/other.rs · Cargo.toml(windows-sys 기능) · ai/links.rs | 허용 밖 주소 거부 테스트·Linux xdg-open 가짜 실행(env 에 AppImage 경로 없음, T1.7) | P3 | implementer |
| P16 | CLI 로그인 세션(ai) | ai/auth/mod.rs · ai/auth/cli_login.rs · ai/auth/cli_login_tests.rs · ai/exec.rs · ai/mod.rs | T12.4(10분 마감·취소 → 프로세스 0개, 가짜 CLI)·주소 호스트 거르기·코드 stdin·env 무키 | P2·P3 | implementer | · **완료**(2026-12-10, cli_plan·cli_login·cli_logout 셋으로 나눔, 수치 limits.json, 로그아웃 실패 E_LOGIN+card, 코드 쓰기 5회 상한·끝 뒤 Url 없음·Debug 가림. 콜백 락 밖으로·끝난 세션 url 테스트는 P16_r5)
| P17 | 로그인 명령(CLI 분)·링크 명령·종료 정리 — **완료**(2026-12-15 대조, 커밋 20f9924·981b749·e9d5875·5c21ec9) | settings/login_commands.rs · settings/login_tests.rs · settings/mod.rs · lib.rs | T12.4(명령 경계)·T12.15(로그아웃 실행·재확인)·`settings_open_link` 대상 검사 | P6·P15·P16 | implementer |
| P18 | 루프백 수신·PKCE — **완료**(P18a 66ec0fa, P18b 6ad4ee1, 2026-12-15. 위조 콜백은 404 후 계속 대기로 바뀜) | ai/auth/loopback.rs · ai/auth/pkce.rs · ai/auth/loopback_tests.rs | state 불일치 E_LOGIN·거절 조용히·10분·취소·포트 실패 E_LOGIN·404 계속 대기 | P16(auth/mod.rs) | implementer |
| P19 | OpenRouter 연결(키 교환·저장·해제) — **완료**(넷으로 나눔: P19a·b add8586, P19c 69c2b5b, P19d 59a3a84, 2026-12-15. settings_login 은 login_session.rs) | ai/auth/openrouter.rs · ai/auth/openrouter_tests.rs · settings/login_commands.rs · settings/login_tests.rs | T12.6(키 교환)·키링 없음 E_KEYSTORE·아무것도 저장 안 함 | P17·P18 | implementer |
| P20 | **취소**(2026-12-15 ChatGPT 연결 없앰 — P20a b8b1e50·P20b 72554f5 는 5a248a3 에서 제거) ~~ChatGPT 등록·인가·교환·ID 토큰 검증~~ | ai/auth/chatgpt.rs · ai/auth/jwt.rs · ai/auth/chatgpt_tests.rs · Cargo.toml(base64·ring 여부 §7-4) | T12.5(state·nonce·서명·iss·aud·exp, 발급 id 반환, 거절) | P18 | implementer |
| P21 | **취소**(2026-12-15 ChatGPT 연결 없앰 — P20a b8b1e50·P20b 72554f5 는 5a248a3 에서 제거) ~~ChatGPT 토큰 저장·갱신 직렬화·회전·폐기~~ | ai/auth/tokens.rs · ai/auth/tokens_tests.rs · ai/http/openai.rs · ai/keys.rs | T12.5(회전·동시 갱신 1회)·T12.16(잠김)·401 → 갱신 1회 | P9·P20 | implementer |
| P22 | **취소**(2026-12-15 ChatGPT 연결 없앰 — P20a b8b1e50·P20b 72554f5 는 5a248a3 에서 제거) ~~ChatGPT 로그인 명령·client id/host id/첫 안내 저장~~ | settings/login_commands.rs · settings/login_tests.rs · settings/mod.rs · settings/conn_commands.rs | T12.5(명령 경계)·`settings_ack_notice`·T12.10(백엔드 1회 저장) | P19·P21 | implementer |
| P23 | ~~jobs 선택·재시도 대상~~ → **P6b 에 흡수, 완료**(2026-12-10, 커밋 b157a71·docs/nav-drafts/s55-p6b-split.md). P8 에서 할 것: jobs/select.rs `runs` 제한·`L_AI_STATUS_NOT_SUPPORTED_YET` 삭제, 키 없음·잠김 직접 선택 단언 다시 넣기 | jobs/select.rs · jobs/select_tests.rs | T12.1·T12.21·T5.7·T5.11·T6.4·T6.5 | P4·P6 | — |
| P24 | jobs 요청·이벤트 정리 — authOverride·retryKey 삭제·provider = 연결 id 는 **P6b 에서 완료**. T7.9 백엔드 몫(넘어온 연결 그대로·auto 불가)은 테스트로 고정 — **완료**(2026-12-10). 기본값 고르기(lastProvider → auto → E_NO_PROVIDER)는 화면 F7 몫 | jobs/commands.rs · jobs/commands_edit.rs · jobs/events.rs · jobs/commands_tests.rs · jobs/commands_edit_tests.rs | T6.1(11종)·T7.9 | P8 | implementer |
| P25 | 일반 항목 명령·창 테마(boot) — **완료**(2026-12-15 대조, 커밋 5813690) | settings/general_commands.rs · settings/general_tests.rs · lib.rs · settings/dto.rs | T12.24(백엔드)·창 생성 때 테마 적용 | P5 | implementer |
| F1(P26a) | ipc v2 — **완료**(2026-12-15, 2fac8bc·db019be·5212dd8·f17caa8. `order: SubId[]` 좁히기는 aiStore 와 함께 F5) | ipc/settings.ts · ipc/jobs.ts · ipc/ipc.test.ts · ipc/ipc.jobs.test.ts | 새 명령 래퍼·Channel·타입 테스트 | P6·P17·~~P22~~·P24·P25 (→ 2026-12-15 ChatGPT 연결 없앰: P22 취소로 의존에서 뺌) | implementer |
| F2(P26b) | 상단 탭 줄 — **완료**(2026-12-15 대조, 커밋 6cd049d) | shell/TopNav.tsx · shell/TopNav.module.css · shell/TopNav.test.tsx · shell/AppFrame.tsx · shell/AppFrame.test.tsx (+삭제 Sidebar 3개) | T1.9(새)·T1.10 유지 | — (병렬 가능) | implementer |
| F3(P26c) | 테마·글자 크기 적용 — **완료**(2026-12-15, 29e4634. 대화창 `--chat-font` 적용은 F9) | ui/tokens.css · shell/useGeneralAttrs.ts · shell/AppFrame.tsx · features/settings/generalStore.ts · shell/useGeneralAttrs.test.ts | T12.11(테마 시스템 따라감, jsdom matchMedia 모의)·T12.24(화면 적용) | F1·F2 | implementer |
| F4(P27a) | 설정 창 틀 + 일반·정보 절 — **완료**(2026-12-15, 9796173·F4c 시작 확인 autoUpdate·지금 확인 알림줄. 옛 모달 내용은 AiSection.tsx 로 옮김, 카드화는 F5·F6) | features/settings/SettingsWindow.tsx(+css) · GeneralSection.tsx · AboutSection.tsx · SettingsWindow.test.tsx (+삭제 SettingsDialog.tsx) | T12.11(절 이동)·T12.24·T1.11(`지금 확인`·자동 끔) | F1·F3 | implementer |
| F5(P27b) | 구독 카드·로그인 흐름 — **완료**(2026-12-15, 4f3cc03·9a72ecb. CLI 로그인 명령 실패 문구 `로그인하지 못했습니다` 는 백엔드 card 키 필요 — login_session.rs 나눈 뒤) | features/settings/AiSection.tsx · SubCard.tsx · loginStore.ts · aiStore.ts · SubCard.test.tsx | T12.13(9상태 화면)·T12.4(화면)·T12.15(확인창)·~~T12.10(첫 안내)~~(→ 2026-12-15 ChatGPT 연결 없앰) | F4 | implementer |
| F6(P27c) | 키 카드·OpenRouter 카드 — **완료**(2026-12-15, a04ced7·2dbac42·F6c 구독 카드 모델 칸·OpenRouter 잠금 풀기) | features/settings/KeyCard.tsx · FreeCard.tsx · keyInput.ts · AiSection.tsx · KeyCard.test.tsx (+삭제 ProviderRow.tsx) | T12.16·T2.6 대체·T2.8(화면) | F5 | implementer |
| F7a(P28a) | 연결 고르기 순수 규칙 — **완료**(2026-12-15, 41800c9. index 공개는 F7b) | features/settings/connChoice.ts · connChoice.test.ts | T12.12(쓸 수 있는 연결만·묶음·자동 대상·기본값·이번 요청 choice) | F1 | implementer |
| F7b(P28a') | 연결 칩·팝업 부품 — **완료**(2026-12-15, 모델은 ID 표시 — 짧은 이름표는 백엔드 choice 칸 필요) | features/settings/ConnChip.tsx · ConnPopover.tsx · Chip.module.css · index.ts · ConnPopover.test.tsx | T12.12(화면)·안내 문구 3종·강도 버튼 지원만·`모델 관리…` | F7a | implementer |
| F8(P28b) | 생성 화면 칩·실패 버튼·~~요금제 줄~~(→ 2026-12-15 ChatGPT 연결 없앰) — **완료**(2026-12-15, 칩은 직접 고른 연결을 못 쓰게 돼도 유지(F5 예외 자동 전환 없음)·providerError alert 줄, ProviderField·ModelEffortField·Fields.module.css 삭제는 F9 로) | features/generate/GenerateForm.tsx · generateDraft.ts · FailPanel.tsx · ~~features/settings/PlanUsageLine.tsx~~ · features/generate/model.test.tsx (+삭제 ProviderField·ModelEffortField·Fields.module.css) | T5.12(칩)·~~T12.10(요금제 줄·사용량 관리 주 버튼)~~(→ 2026-12-15 ChatGPT 연결 없앰)·T12.21(버튼 이름)·T6.1 화면 | F7b | implementer |
| F9(P28c) | 편집기 칩·맞춤법·글자 크기·~~요금제 줄~~(→ 2026-12-15 ChatGPT 연결 없앰) — **완료**(2026-12-15, F9a 칩·spellCheck·`--chat-font`·ModelChip 삭제, F9b 옛 ProviderField·ModelEffortField·Fields.module.css·문구 키 10개 삭제, F9c ConnChip `popoverFill`) | features/editor/ChatPane.tsx · ChatColumn.tsx · features/settings/index.ts · features/editor/chip.test.tsx · features/editor/chat.test.tsx (+삭제 ModelChip.tsx) | T12.20·T7.9(화면)·맞춤법 속성 | F7b·F8 | implementer |
| F10(P29) | ~~배지 4점·ChatGPT 첫 사용 안내 창~~ → 2026-12-15 ChatGPT 연결 없앰: 배지 3점만 — **완료**(2026-12-15, providerError conns 기준·테스트 고정값 withConns) | features/settings/ConnBadge.tsx · ~~ChatgptNotice.tsx~~ · providerError.ts · shell/AppFrame.test.tsx | T12.13(배지)·~~T12.10(첫 안내 1회)~~ | F5 | implementer |
| P30 | **완료**(2026-12-15, 아래 실제 확인) — **통합 확인**(2026-12-15 자동 부분 완료 — P30a 연결 7종 종단·T12.8 로그·이벤트·요청·CLI, P30b 키 4종 파일·DTO, P30c 오류 detail 은 JSON `error.message` 만·env 지우기 목록 `cleared_envs` 단일 원천. 실제 확인은 사용자 승인 대기): 가짜 HTTP·가짜 CLI 로 8종 종단 시험 파일 + 키·토큰 원문 노출 검사(설정 파일·로그·명령줄·화면 데이터) + 실제 확인(사용자 승인: ~~ChatGPT 실제 로그인·갱신 토큰 길이 측정~~(→ 2026-12-15 ChatGPT 연결 없앰)·OpenRouter 무료 1회·anthropic 키 1회). **실제 확인 2026-12-15(Linux, 사용자+메인)**: OpenRouter PKCE 로그인 ○(localhost 콜백 페이지·키 교환 200·키링 저장) · OpenRouter 무료 생성 ○(muse-ember 1회 38초, 영어 요청 → 영어 시안) · 모델 목록 조회 ○(724바이트, 무료 6종) · 상태줄 OpenRouter 사용량 ○ · Anthropic 키 등록 ○(끝 4자리만) · Anthropic 키 생성 ○(메인이 Xvfb 실기로 칩 `Anthropic 키 · Haiku` 1회, 200·10초, 영어 요청 → 영어 시안 — 앞선 사용자 생성은 칩 `자동` 이라 Claude 구독으로 돎) · 테마 다크 ○ · 칩 팝업 닫힘 ○(Xvfb 실기) · 데이터 폴더 키 형식 문자열 0건 · 고친 것: OpenRouter 카드 연결 판정(78ccb2d)·agy 상태 확인 `login --status`(65a9061)·팝업 닫힘(62b69c0) | jobs/conn_e2e_tests.rs · ai/http/fake_server.rs · (실측 결과는 메인이 문서에) | F12 완료 기준·T12.8·T12.1~T12.26 전체 | 전부 | implementer + runner |
| P31 | 문서 동기화: baseline D3·D5·D7, structure.md, ai-cli.md(직접 연결 절), ui.md(왼쪽 메뉴 줄 삭제), 명세 상태 줄 | docs 만 | 문서와 코드 일치 | P30 | documenter(안내 파일은 메인) |

- **직렬 경로(가장 긴 것)**: P1 → P3 → P7 → P8 → P9 → ~~P21 → P22 →~~ F1 → F4 → F5 → F6 → P30 (~~12단계~~ → 10단계, P21·P22 취소 2026-12-15 ChatGPT 연결 없앰).
- ChatGPT 연결 제거 발주 표: docs/nav-drafts/s55-chatgpt-removal.md(2026-12-15, F12 첫 줄)
- **병렬 묶음**(같은 파일을 동시에 두 발주에 주지 않는다):
  - 묶음 ① P1 끝난 뒤: P2 · P3 · P12 (+ F2 는 언제든)
  - 묶음 ② P3 뒤: P4(P2 뒤) · P5 · P7 · P15 · P16(P2 뒤)
  - 묶음 ③: P6(P4·P5) · P8(P7) · P18(P16)
  - 묶음 ④ P8 뒤: P9 · P10 · P11 — 셋 다 `ai/http/run.rs` 에 한 줄씩 더한다. **run.rs 를 겹치지 않게 하려면 차례로 하거나 P8 에서 등록 표를 미리 만들어 둔다**(권장: P8 이 `dialect_for(conn)` match 를 4갈래 자리까지 만들고, P9~P11 은 방언 파일만 채움 → run.rs 는 P13 만 다시 만짐)
  - 묶음 ⑤: P13 · P14 · P17 · ~~P20~~ · P23 · P25 (P20 취소)
  - 묶음 ⑥: P19 · ~~P21~~ · P24 (P21 취소) / 화면 F7a·F7b 는 F1 뒤 F4 와 병렬(F7b 의 `index.ts` 를 F9 가 다시 만지므로 F9 는 F7b 뒤)
- **shared/messages.ko.json 은 직렬 지점이다.** E_ 코드는 P7 에서 한 번에 넣는다. 화면 문구 키는 화면 발주(F2~F10)가 차례로 더한다(병렬 화면 발주끼리는 문구 키를 겹치지 않게 미리 나눠 준다 — 메인이 발주 Note 로 키 이름표를 줌).
- `lib.rs` 를 만지는 발주(P6·P14·P17·P25)는 같은 묶음에 두지 않는다. P14·P17·P25 가 묶음 ⑤에 함께 있으므로 **lib.rs 등록은 셋 중 마지막 하나에서 몰아 하거나 차례로 한다**(권장: 차례로, 각 1~3줄).

---

## 7. 사용자·메인이 정할 것 (권장 먼저)
사용자에게 물을 것
1. **OpenRouter 모델 목록 상한**(명세 1MiB·500개 vs 실측 518개 [실측 s55-terms]) — (권장) OpenRouter 만 2000개·4MiB, 고정 무료 목록과 겹치는 것만 남김 / 명세대로 500개(지금 크기면 늘 고정 목록으로 떨어짐) / 개수 상한 없이 바이트 상한만
2. **API 키 연결의 조회 목록 거르기**(OpenAI 목록에는 음성·임베딩 모델도 섞임 [추정]) — (권장) 고정 목록과 같은 계열 접두(예 `claude-`·`gpt-`·`o`·`gemini-`)만 더함 / 조회한 것 모두 / 키 연결은 조회 안 함(고정 목록만)
3. **SVG 첨부를 HTTP 연결로 보낼 때** — (권장) 지금처럼 텍스트 설명으로 대체(새 크레이트 없음) / PNG 로 래스터화해 보냄(resvg 계열 새 의존)
4. ~~**ChatGPT ID 토큰 서명 검증**~~ → 2026-12-15 ChatGPT 연결 없앰(질문 소멸) — (권장) 공식 지침대로 JWKS 로 서명까지 검증(`ring` 사용, 잠금 파일에 있음 [실측 Cargo.lock:3883], 라이선스는 P1 확인) / 토큰 엔드포인트에서 TLS 로 직접 받은 토큰이라 서명은 건너뛰고 iss·aud·exp·nonce 만(OIDC 가 허용하나 지침과 다름)
5. ~~**키링에 키가 잠겨 있을 때 ChatGPT 카드 상태 글자**~~ → 2026-12-15 ChatGPT 연결 없앰(카드 없음)(9종 표에 없음) — (권장) `연결을 확인하지 못했습니다`(빨강) + `잠금 풀기` 버튼 / `로그인 필요`(회색) / 새 상태 `잠김` 추가(표 10종)
6. **`다른 계정으로 로그인`**(CLI) — (권장) 확인 뒤 로그아웃 → 로그인을 차례로 / 로그인 명령만 다시 실행
7. **설정 창 `스킬` 절**(단계 5.6) — (권장) 5.5 에서는 절 목록에 넣지 않음 / 빈 자리 화면으로 미리 보임
8. **Windows 자격 증명 크기 실측** — (권장) 단계 7 로 미루고 P30 에서 Linux 실제 로그인으로 갱신 토큰 길이만 잼(1200자 넘으면 2항목 분할 도입) / 지금 Windows 기계에서 실측

결정(2026-12-10 사용자 확정): 1~8 모두 권장 답대로.

메인이 정할 것(사용자 질문 아님)
- M1 키링 target 이름: (권장) Anthropic·OpenAI 키는 옛 `popeditor:claude`·`popeditor:codex` 재사용 / 새 이름 + 1회 옮기기
- M2 생성 원시 스트림 상한: (권장) 모은 텍스트 1MiB + 원시 16MiB / 원시 1MiB(결과가 작아도 넘칠 수 있음)
- M3 대체로 지우는 파일을 발주 파일 수(≤5)에 셀지: (권장) 지우기는 따로 표시하고 세지 않음 / 셈(그러면 F2·F4·F6·F8·F9 를 둘로 나눔 — 중간 상태에 안 쓰는 코드가 남아 규칙과 충돌)
- M4 옛 apiKey 제공자의 모델 설정을 키 연결로 옮길지: (권장) 옮기지 않음(키 연결은 기본값) / claude→anthropic·codex→openai 로 복사
- M5 CLI 연결 이미지는 축소하지 않음(지금 경로 전달 유지): (권장) 유지 / CLI 도 축소 사본 전달
- 결정: M1~M5 모두 권장 답대로 (메인 결정 2026-12-10)

## 8. [모름] 목록과 확인 발주
| [모름] | 확인 발주 |
|---|---|
| reqwest 직접 의존 때 새 크레이트 수·기능(stream) | P1 ① |
| jpeg-encoder·ring 라이선스·의존 | P1 ① |
| OpenAI discovery 주소·authorize/token/revocation/jwks endpoint·ID 토큰 alg·계정 종류 claim | P1 ② |
| ~~ChatGPT preview 제한 세부·한국어 버튼 표기 허용~~ → 2026-12-15 ChatGPT 연결 없앰 | P1 ② |
| OpenRouter 127.0.0.1 콜백 허용 | P1 ③ |
| 방언별 끝 이벤트·구조화 출력 칸·한도 오류 문자열 | P1 ④ (가짜 서버 시나리오에 반영 P8~P11) |
| codex `login` TTY 없이 동작·주소 호스트·로그아웃 출력 | 개발 기계에 codex 미설치(2026-12-10 사용자) → P30 또는 단계 7, 그 전까지 claude 실측과 같은 처리(주소 표시·코드 붙여넣기)로 가정 |
| `claude auth login` 이 이미 로그인된 상태에서 계정을 바꾸는지·OAuth 완료 뒤 스스로 끝나는지 | P1 ⑤ / P30 실제 확인 |
| WebKitGTK `prefers-color-scheme`·OS 변경 즉시 반영 | P1 ⑥ (안 되면 F3 에 ThemeChanged 대안) |
| WebKitGTK textarea 맞춤법 사전 | P1 ⑥ |
| WebKitGTK `navigator.clipboard.writeText`(로그인 주소 `복사`) | P1 ⑥ (안 되면 읽기 전용 입력칸 선택으로 대체, F5) |
| ~~ChatGPT 갱신 토큰 길이~~ → 2026-12-15 ChatGPT 연결 없앰 | ~~P30(실제 로그인, 사용자 승인)~~ |
| Windows 자격 증명 2560바이트 실제 거부·토큰 저장 | 단계 7 |
| Windows 에서 CLI 가 파이프 stdin 으로 코드를 받는지 | 단계 7 |
| Linux 시스템 프록시 env 아래 reqwest 동작 | P30 (가능하면) / 단계 7 |
| `::1` 만 쓰는 환경의 OpenRouter localhost 콜백 | P18 테스트(이중 묶기) + P30 |

## 9. 새 폴더 안내 파일 초안 (메인이 승인 후 옮김, 각 30줄 이하로 다듬기)
- `app/src-tauri/src/ai/http/CLAUDE.md` — 역할: HTTPS 직접 호출(클라이언트·SSE·방언 4종·이미지 본문·모델 조회). 회사 API 모양·시간 제한·재시도 규칙이 바뀔 때 수정된다. 설계: 이 문서 V-1·V-5·V-8·V-9. 진입점: `run_http(&RunInput, &Conn) -> Result<String, RunError>`·`models::fetch`. 의존: render(image_fit)·reqwest·tokio·base64·redact·error. 금지: tauri·storage·settings, `#[cfg]`(OS 분기), 키를 URL·로그·오류 params 에, 운영 빌드의 http://. 규칙: 키는 헤더만, 재시도는 429·503·529 만 2초·5초(Retry-After 20초 상한), 모은 본문 1MiB, 방언 파일은 순수(요청 만들기·이벤트 해석·오류 분류). 테스트: `cargo test -p popeditor ai::http` — 가짜 서버.
- `app/src-tauri/src/ai/auth/CLAUDE.md` — 역할: 로그인(CLI 로그인 프로세스·ChatGPT OAuth·OpenRouter PKCE)·루프백 수신·토큰 수명. 로그인 흐름·토큰 규칙이 바뀔 때 수정된다. 설계: V-4·V-6·V-7. 진입점: `cli_login::start/cancel/code/logout`·`chatgpt::login`·`openrouter::login`·`tokens::access`·`LoginSessions`(boot manage). 의존: platform(open_url·kill_tree·자격 증명)·ai(exec::base_command·keys·links)·redact. 금지: 토큰·코드를 로그·화면·argv 에, 0.0.0.0 묶기, 고정 포트, 권한 우회 플래그. 규칙: 세션 하나, 10분 마감, state 불일치는 저장 없이 E_LOGIN, 갱신 토큰은 받은 즉시 키링 교체 후 메모리 갱신, 갱신은 한 번에 하나. 테스트: `cargo test -p popeditor ai::auth` — 가짜 CLI·가짜 서버.

## 10. 손대지 않아도 되는 것
- crates/core(project.json `lastProvider` 형식 포함)·projects 모듈 — 연결 id 가 지금 형식 검사를 그대로 통과한다 [실측 projects/edit.rs:22]
- jobs 의 attempts·apply_ops·generate/edit 흐름·`ai::run::run` 주입 구조 — 시그니처 불변
- ai 의 CLI 어댑터(claude·codex·agy.rs)·discover·workdir·exec 의 env 정리 목록(공유만 함)·API 키 1~512자 정책
- fonts·presets·templates·assets·canvas·domain·update(`update_check` 재사용)
- tauri.conf.json CSP·capabilities(새 권한 없음)
- `generate_tests.rs`(500줄)·`commands_tests.rs`(471줄) — 더하지 않고 새 테스트 파일로
