# 단계 5.5 AI 연결 설계 (connect) — F12 직접 연결·로그인·설정 창

> 상태: **확정(2026-12-10)**
> 근거: 명세 `docs/spec/popeditor.md` F12 · 구조안 `docs/nav-drafts/s55-structure.md`(architect 초안, 사용자 결정 8건·메인 결정 M1~M5 반영) · `docs/nav-drafts/s55-terms.md` · baseline D3·D5·D7
> 표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 경로는 `app/` 기준.
> 발주 분할은 docs/nav-drafts/s55-structure.md §6.
> 되돌리기 어려운 결정(**[되돌리기 어려움]**)은 셋이다: 연결 id(V-2), settings.json formatVersion 2(V-3), 키링 target 이름(V-4). v0.1.0 이 처음 배포하므로 지금 정하는 비용이 가장 낮다.

## 0. 결론
- 새 백엔드 모듈은 없다. HTTP·OAuth·CLI 로그인은 `ai` 안의 `ai/http/`·`ai/auth/` 하위 폴더에 둔다. 명령 경계는 `settings`, 브라우저 열기는 `platform`, 이미지 축소는 `crates/render`(순수 함수)가 맡는다.
- 연결 id 는 평평한 문자열 8개다. 기존 `claude`·`codex`·`agy` 는 그대로라서 project.json `lastProvider`·jobs 요청 `provider`·`choice.provider` 는 칸 이름과 형식을 바꾸지 않고 값만 넓어진다 [실측 projects/edit.rs:22 형식 = 소문자·숫자·`-`].
- 화면은 `shell` 의 상단 탭 줄과 `features/settings` 확장(큰 설정 창·연결 칩 공용 부품)이다. 새 feature 폴더는 없다.

---

## V-1 baseline D7 갱신 — `ai` 안에서만 HTTPS
- **결정**: AI 연결은 `ai` 모듈 안에서만 한다. CLI 실행(구독 Claude·Codex·Antigravity)과 HTTPS 직접 호출(~~ChatGPT·~~API 키 3사·OpenRouter, 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄))을 함께 쓴다. 다른 모듈(jobs·settings·projects…)과 화면은 네트워크를 직접 쓰지 않는다(예외: `update`, 기존). D4 의 "API 방식 도입 조건"은 충족됐다(2026-12-10 사용자 확정).
  - 허용 호스트는 `ai/conn.rs` 상수 한 곳: `api.anthropic.com`·`api.openai.com`·~~`auth.openai.com`~~·`generativelanguage.googleapis.com`·`openrouter.ai`. 운영 빌드는 `https://` 만. 테스트 빌드만 주입한 `http://127.0.0.1:<포트>`(가짜 서버)
  - 사용량 조회(F13, 2026-12-14 사용자 확정): Claude·Antigravity 는 공식 CLI 로만. Codex 는 `ai/usage/` 만 CLI 가 저장한 토큰을 읽고, 정확히 `https://chatgpt.com/backend-api/wham/usage` 한 주소에만 보낸다. `chatgpt.com` 은 생성 호출의 허용 호스트가 아니다. redirect 는 따라가지 않고, User-Agent 는 우리 앱 이름이다. 토큰 파일은 읽기만(갱신·쓰기 없음), 저장·로그 없음. 약관 위험은 F13 근거 칸. 401 쉼 해제는 jobs 가 생성·수정 성공 이벤트를 보내기 직전에 `UsageCache::resume(연결 id)` 를 직접 부른다(요청한 시안을 다 얻었거나 건너뛴 변경 0일 때만, 429 대기는 건드리지 않음 — 2026-12-15 사용자 확정). ai/usage 를 settings 밖에서 부르는 유일한 곳
  - 스킬 가져오기(F15, 단계 5.6, 메인 결정 2026-12-15): 링크로 받는 SKILL.md 는 `ai/http/skill_fetch.rs` 만, 정확히 `https://api.github.com/repos/{주인}/{저장소}/contents/{폴더}/SKILL.md?ref={브랜치}` 한 모양의 `api.github.com` 에만 보낸다. 무인증·GET 한 번·재시도 0회·리다이렉트 안 따라감·본문 1MiB·마감 30초, 보내는 헤더는 Accept 와 User-Agent(우리 앱 이름)뿐. `api.github.com` 은 생성 호출의 허용 호스트가 아니다. 근거 `nav-drafts/s56-structure.md` §1-4
  - 루프백 수신(OAuth 콜백)은 `ai/auth/loopback.rs` 한 곳에서만, 묶는 주소는 127.0.0.1(·::1) 만
  - CSP(connect-src)는 바꾸지 않는다. 화면은 HTTP 를 쓰지 않는다
- **대안**: (B) 형제 모듈 `api` 신설 — jobs·settings 가 두 모듈을 알아야 하고 usable 판정이 둘로 갈라진다(사용자 기각 2026-12-10). (C) 화면 fetch — 키가 웹뷰에 닿아 보안 규칙 위반 → 기각.
- **이유**: jobs 는 `ai::run::run(&RunInput)` 한 점으로만 실행한다. 이 이음매 뒤에서 전송 방식을 나누면 jobs 흐름(attempts·apply_ops)이 바뀌지 않는다.
- **포기하는 것**: ai 가 커진다(지금 3,733줄 [실측] → 약 7,500줄 [추정]). 하위 폴더 2개와 안내 파일 2개가 는다.
- **되돌리기 비용**: 낮음. 문서와 ai 안내 파일의 금지 줄만 바뀐다.

## V-2 연결 모델 — 제공자 × 연결 방식 ~~8종~~ → 7종(2026-12-15 ChatGPT 연결 없앰, F12 첫 줄) [되돌리기 어려움: id]
- **결정**: 연결 표를 `ai/conn.rs` 에 데이터 한 줄 = 연결 하나로 둔다. id 는 저장(project.json `lastProvider`·settings `order`·`models` 키)되므로 바꾸지 않는다(2026-12-10 사용자 확정: 연결 목록·짧은 이름).

| id | 묶음 | 전송 | 짧은 이름 / 전체 이름 | 이미지 | 자동 후보 | 키링 target(V-4) |
|---|---|---|---|---|---|---|
| `claude` | 구독 | CLI `claude` | Claude / Claude 구독 | 예(경로) | 예 | 없음 |
| ~~`chatgpt`~~ | ~~구독~~ | ~~HTTPS OpenAI Responses(Bearer 접근 토큰)~~ | ~~ChatGPT / ChatGPT 구독~~ | ~~예(본문)~~ | ~~예~~ | ~~`popeditor:chatgpt`~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄) |
| `codex` | 구독 | CLI `codex` | Codex / Codex 구독 | 예(경로) | 예 | 없음 |
| `agy` | 구독 | CLI `agy` | Antigravity / Antigravity 구독 | 아니오(텍스트) | 예 | 없음 |
| `anthropic` | API 키 | HTTPS Anthropic Messages | Anthropic 키 / Anthropic API 키 | 예(본문) | 아니오 | `popeditor:claude`(옛 이름 유지) |
| `openai` | API 키 | HTTPS OpenAI Responses(키) | OpenAI 키 / OpenAI API 키 | 예(본문) | 아니오 | `popeditor:codex`(옛 이름 유지) |
| `google` | API 키 | HTTPS Gemini generateContent | Google 키 / Google API 키 | 예(본문) | 아니오 | `popeditor:google` |
| `openrouter` | 무료 | HTTPS OpenRouter chat completions | OpenRouter / OpenRouter 무료 | 아니오(텍스트) | 아니오 | `popeditor:openrouter` |

  - 표 순서가 기본 순서다. ~~구독 4개 기본 우선순위는 claude → chatgpt → codex → agy 다(D5: ChatGPT 는 Claude 다음).~~ → 구독 3개 기본 우선순위는 claude → codex → agy 다(2026-12-15 ChatGPT 연결 없앰).
  - 짧은/전체 이름 문구는 `messages.ko.json` `L_CONN_<ID>`·`L_CONN_<ID>_FULL` 에 둔다.
  - 이름 정리: 코드·IPC 의 "provider" 는 "연결 id" 를 뜻한다. 칸 이름(`provider`·`lastProvider`·`choice.provider`)은 바꾸지 않는다. 바꾸면 테스트 수십 곳과 저장 칸 이름이 함께 움직이는데 얻는 것은 이름뿐이다 [제안].
  - 요청 `choice`: `{provider: <연결 id>, model: string|null, effort: string|null}` 모양 그대로. 생성 요청 `provider` 는 `"auto"` 또는 연결 id, 수정 요청은 연결 id 만(auto 는 화면이 해석). `authOverride` 칸과 이벤트 `failed.retryKey` 는 **없앤다**(D1). `retryOther` 는 대상 연결 id 를 담는다.
  - 마지막 사용 연결: project.json `lastProvider` 에 연결 id 를 그대로 쓴다. projects·core 는 바꾸지 않는다. 모르는 값은 화면이 '사용 불가 → 자동'(D2)으로 처리한다.
  - 상태 모델: 구독 카드 상태 9종(F12 표)을 `ai::overview` 가 순수 함수로 계산한다. 키 연결 3개와 OpenRouter 는 '키 있음·없음·잠김' 3값. 자동 = 우선순위 순 구독 중 `연결됨` 첫 번째. `다른 제공자로 재시도` 대상(D3) = 다음 사용 가능 구독 → `구독이 아닌 방식으로 로그인됨` 카드 → anthropic → openai → google → openrouter.
  - ~~키링이 잠겨 ChatGPT 갱신 토큰을 못 읽으면 카드는 `연결을 확인하지 못했습니다`(빨강) + `잠금 풀기` 다. 상태는 9종 그대로다(2026-12-10 사용자 확정).~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄)
- **대안**: (B) 2단 키 `{vendor, method}` — 저장 칸이 객체가 돼 project.json·jobs 요청 모양이 바뀌고 D5 이전 코드가 필요하다. (C) 새 id 체계(`sub-claude`·`key-anthropic`…) — 옛 id 를 읽는 이전 함수가 필요하다 → 모두 비권장.
- **포기하는 것**: 같은 회사의 구독과 키(claude·anthropic)를 묶는 정보가 id 에 없다. 필요하면 conn 표의 `vendor` 칸으로 얻는다.
- **되돌리기 비용**: **높음**. id 는 사용자 데이터(프로젝트·설정)에 남는다. 새 연결 추가는 표 한 줄 + 문구 키 + 방언 파일 1개다.

## V-3 settings.json formatVersion 2 이전 [되돌리기 어려움]
- **결정 — ChatGPT 연결 없앰(메인 결정 2026-12-15, F12 첫 줄)**: formatVersion 2 그대로, 읽을 때 `order`·`disabled`·`models` 의 `chatgpt` 와 `ai.chatgpt` 칸을 버린다(연결 표 기준 정규화, 다음 저장 때 사라짐). v1 → v2 이전은 ChatGPT 를 끼우지 않는다. 아래 모양의 `chatgpt` 는 그 전 결정
- **결정 — 모양**(formatVersion 2, 메인 결정 2026-12-10):
```
{ "formatVersion": 2,
  "ai": { "order": ["claude","chatgpt","codex","agy"],      // 구독 4개만, 중복 없음 (그 전 결정 — 지금은 chatgpt 없는 3개)
          "disabled": ["agy"],                               // '이 앱에서 쓰지 않음'
          "models": { "<연결 id>": {"model": "…"|null, "effort": "…"|null} },
          "chatgpt": { "clientId": "…"|null, "hostId": "urn:uuid:…", "noticeSeen": false },  // 없앰(2026-12-15)
          "subUsage": true, "usageDisplay": "used"|"remaining", "usageFormat": "compact"|"verbose", "usageHidden": [] },  // F13, 칸 없으면 기본값(2026-12-14)
  "general": { "theme": "system"|"dark"|"light", "chatFont": "small"|"medium"|"large",
               "spellcheck": true, "autoUpdate": true } }
```
  - `auth` 칸은 없어진다. 키 연결의 사용 가능 여부는 '키가 키링에 있음'만으로 정한다.
  - F9 마지막 출력 폴더는 단계 6 에서 `output` 칸으로 추가한다(칸 추가라 버전은 그대로).
- **결정 — 읽기**(`settings/migrate.rs`, 순수 함수 `v1_to_v2`):
  1. `formatVersion` 만 먼저 읽는다. 1 이면 이전 함수, 2 면 v2 읽기, 3 이상은 지금처럼 "더 새 형식 → 기본값·저장 거부".
  2. ~~v1 `order` 에 `chatgpt` 를 `claude` 바로 뒤에 끼운다. claude 가 없으면 맨 앞(2026-12-10 사용자 확정 D5).~~ → 끼우지 않는다(2026-12-15 ChatGPT 연결 없앰, 위 결정 줄)
  3. v1 `auth.<id>`: `"account"`·`"apiKey"` 는 버린다. 키는 V-4 의 옛 target 을 그대로 써서 Anthropic·OpenAI 키 연결로 보인다. 그 밖 값은 **그 제공자만** 버리고 WARN 한 줄(`settings migrate unknown auth id=<id>`). 파일 전체를 `.corrupt` 로 보내지 않는다(2026-12-10 사용자 확정).
  4. v1 `models.{claude,codex,agy}` 는 그대로 옮긴다. 키 연결의 모델은 기본값(옛 apiKey 제공자의 모델 설정은 옮기지 않음, 메인 결정 2026-12-10 M4).
  5. v2 읽기도 관용으로 한다. 칸마다 문자열로 읽고 정규화한다. 모르는 연결 id 는 버리고, 빠진 구독 id 는 기본 순서대로 뒤에 붙이고, 중복은 첫 번째만 남긴다. `general` 의 모르는 값은 그 칸만 기본값 + WARN. 형식 자체가 깨진 JSON 만 `.corrupt` 로 보낸다.
- **결정 — 쓰기**: 읽기는 다시 쓰지 않는다. 첫 저장 때 v1 원본을 `settings.json.bak` 으로 복사한 뒤 v2 를 원자적 쓰기로 쓴다(D5 "쓰기 전환 전 .bak").
- **롤백**: 옛 앱이 v2 파일을 만나면 `Newer(2)` → 기본값·저장 거부 [실측 store.rs:89]. 파일을 덮지 않아 데이터는 잃지 않는다. 옛 판을 계속 쓰려면 `.bak` 을 되돌린다(안내 문서 한 줄). 옛 판 읽기 제거는 v0.2 이후에 다시 본다.
- **대안**: (B) formatVersion 1 유지 + 칸 추가만 — 옛 판이 `order` 를 3개로 줄여 ChatGPT 순서를 잃는다. (C) 엄격 serde 유지 — 값 하나가 늘면 파일 전체를 잃는다 → 기각.
- **포기하는 것**: 옛 판으로 롤백하면 설정이 기본값으로 보인다(파일은 남음).
- **되돌리기 비용**: **높음**. v0.1.0 이 이 형식을 처음 배포한다.

## V-4 토큰·키 저장 [되돌리기 어려움: target 이름]
- **결정 — target 이름**(메인 결정 2026-12-10 M1): `popeditor:<이름>` 형식 유지 [실측 keys.rs `target()` · platform `check_cred_target` 은 `popeditor` 접두 검사].
  - Anthropic 키 = `popeditor:claude`, OpenAI 키 = `popeditor:codex` — **옛 이름 그대로**. 이전 코드 0줄이고 F12 "옛 apiKey → 그 키를 Anthropic·OpenAI 키 연결로 보임"이 저절로 성립한다. 대응은 conn 표 `key_target` 칸 한 곳에 두고 이유를 한 줄로 적는다.
  - 새로 `popeditor:google`·`popeditor:openrouter`·~~`popeditor:chatgpt`(ChatGPT 갱신 토큰)~~(2026-12-15 ChatGPT 연결 없앰, F12 첫 줄). 테스트 빌드의 무작위 접두(keys.rs `cfg(test)`)는 새 target 에도 적용한다.
- **결정 — 무엇을 어디에**(2026-12-10 사용자 확정): API 키 3개·OpenRouter 키~~·ChatGPT **갱신 토큰만**~~ 키링. ~~ChatGPT 접근·ID 토큰은 메모리에만. 발급 client id·host id 는 비밀이 아니므로 settings.json.~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄)
- ~~**결정 — 갱신 직렬화·회전**(`ai/auth/tokens.rs`): 상태 `Mutex<Tokens>` + 갱신 전용 `Mutex<()>`(single-flight). `access(now)` = 만료 60초 전이면 갱신 락 → 다시 확인 → 키링에서 갱신 토큰 읽기 → POST → **새 갱신 토큰을 키링에 먼저 쓰고** → 메모리 접근 토큰 교체. `earliest_refresh_at` 이 있으면 그 전에는 갱신하지 않는다.~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄, 갱신 토큰 코드 제거됨). 아래 세 줄도 같다
  - ~~서버가 회전한 뒤 키링 쓰기가 실패하면 옛 토큰은 이미 무효다. ERROR(원인 `cred write`) + 카드 `로그인 필요` + E_KEYSTORE. 막을 방법이 없어 숨기지 않는다.~~
  - ~~호출 중 401 이면 강제 갱신 1회 + 1회 재시도. 갱신이 `invalid_grant` 면 키링 항목 삭제 → `로그인 필요` → E_LOGIN.~~
  - ~~늦은 응답(메인 결정 2026-12-14): 갱신 응답을 쓰기 직전에 키링의 갱신 토큰이 보낸 것과 같은지 다시 본다. 그사이 로그아웃·재로그인으로 바뀌었으면 응답을 버린다(지운 토큰이 되살아나지 않게).~~
  - ~~동시 401(메인 결정 2026-12-14): 강제 갱신은 거절된 접근 토큰을 함께 받는다. 갱신 락을 얻었을 때 메모리 토큰이 이미 다른 값이면 갱신하지 않고 그 값을 쓴다(1회용 갱신 토큰을 두 번 쓰지 않게).~~
  - 받은 토큰·키는 받자마자 `redact` 등록부에 등록한다.
- **결정 — 검사**: API 키는 기존 1~512자. OpenRouter 키는 교환 응답에서 1~512자·인쇄 가능 ASCII 만. ~~갱신 토큰은 1~4096자·인쇄 가능 ASCII 만, 밖이면 E_LOGIN·저장 안 함.~~ → 갱신 토큰 없음(2026-12-15 ChatGPT 연결 없앰)
- ~~**결정 — Windows 2560바이트**: `cred_write` 는 UTF-16 바이트가 2560 을 넘으면 InvalidInput [실측 platform/mod.rs:93] → 영문 1280자까지. 갱신 토큰은 보통 이보다 짧다 [추정]. 실측은 단계 7 로 미루고(2026-12-10 사용자 확정), 5.5 는 Linux 실제 로그인(P30)에서 갱신 토큰 길이만 잰다. **1200자를 넘으면** `popeditor:chatgpt:0`·`:1` 두 항목으로 나눠 저장한다(쓰기 = 둘 다 쓴 뒤 성공, 읽기 = 둘 다 있어야 유효). 지금은 나누지 않는다.~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄, 갱신 토큰 저장 없음)
- **결정 — Linux 키링 없음·잠김**: ~~ChatGPT·~~OpenRouter 로그인은 시작 전에 `cred_status` 로 확인한다. 키링이 없으면 E_KEYSTORE 로 거부하고 브라우저를 열지 않는다. 잠김이면 키 연결·~~ChatGPT·~~OpenRouter 를 모두 사용 불가로 둔다(F2 규칙).
- **대안**: (B) 새 이름(`popeditor:key:anthropic` 등) + 시작 때 1회 옮기기 — 옮기기 실패 경로와 테스트가 는다. (C) 토큰 묶음을 JSON 한 항목에 — Windows 상한에 걸릴 수 있다 → 기각.
- **포기하는 것**: target 이름이 내용과 어긋난다(`popeditor:claude` = Anthropic API 키). 코드 주석 한 줄과 conn 표로 보완한다.
- **되돌리기 비용**: **높음**. 이름을 바꾸면 사용자가 키를 다시 넣거나 다시 로그인해야 한다.

## V-5 HTTP 클라이언트
- **결정**: `reqwest` 0.13 을 앱 크레이트 직접 의존으로 넣는다. 이미 tauri·tauri-plugin-updater 경유로 잠금 파일에 있다 [실측 Cargo.lock:3844]. 새로 내려받는 크레이트는 0개로 본다 [추정 — P1 `cargo tree -i reqwest -e features`]. `tokio` 도 직접 의존으로 `rt`·`time`·`macros` 만 [실측 Cargo.lock:5193].
  - 실행 모델: ai 는 지금처럼 동기 함수다(호출자 `spawn_blocking`). `ai/http/client.rs` 가 호출마다 current-thread tokio 런타임을 만들고 async reqwest 를 돈다. 취소는 `tokio::select!` 로 본문 읽기와 100ms 간격 취소 플래그 확인을 겨룬다(1초 안 취소, F6). ai 는 tauri 를 계속 모른다.
  - TLS 는 rustls + OS 인증서. 회사 프록시는 reqwest 기본 시스템 프록시(env)를 따른다 [추정].
  - **SSE 파싱은 직접 구현**(`ai/http/sse.rs`, 약 80줄). 이벤트 하나 64KiB 초과는 오류. 크레이트는 쓰지 않는다.
- **결정 — 외부 호출 경계**(연결 공통):

| 항목 | 값 |
|---|---|
| 연결 시간 제한 | 10초 → E_NETWORK |
| 전체 시간 | 시도마다 180초(F6, 재시도 대기 포함). 모델 목록 10초 · 토큰/키 교환·갱신·폐기 15초 [제안] |
| 응답 상한 | 생성: 모은 본문 텍스트 1MiB + 원시 스트림 16MiB(메인 결정 2026-12-10 M2, SSE 덧붙임 때문에 원시 1MiB 는 작은 결과에서도 넘는다) · 모델 목록 1MiB·500개(OpenRouter 만 4MiB·2000개, V-9) · 토큰/키 교환 64KiB · 오류 본문 8KiB |
| 재시도 | 429·503·529 만, 본문 읽기 전 상태 코드일 때 2초·5초 뒤 최대 2회. `Retry-After`(초)는 `min(값, 20)`. 대기도 취소 가능. 스트림 도중 한도 오류는 재시도 없이 E_LIMIT. 형식 오류 1회 재요청은 jobs `attempts` 몫 |
| 상태 → 코드 | 401·403 → E_KEY(키)·E_LOGIN(~~ChatGPT·~~OpenRouter~~, ChatGPT 는 갱신 1회 뒤~~) · 429·한도 문자열 → E_LIMIT · DNS·연결·TLS·프록시 → E_NETWORK · 5xx·529·과부하 → E_AI_BUSY · 끝 이벤트(`response.completed` 등) 없이 끝남 → E_BAD_RESPONSE · 그 밖 → `<연결> 오류: <원문 첫 줄 500자, 가림>`(E_CLI 꼴) |
| 인증 헤더 | Anthropic `x-api-key`, OpenAI~~·ChatGPT~~·OpenRouter `Authorization: Bearer`, Google `x-goog-api-key`. URL 쿼리에 키 금지 |
| 측정 | 시도마다 한 줄: `ai: http conn=<id> status=<n> ms=<n> retry=<n> bytes=<n> req=<응답 request-id 앞 8자>`. 재시도 대기 WARN, 최종 실패는 jobs 종단 한 줄(D6-1) |

- **대안**: (B) `ureq` 3(동기) — 새 크레이트가 늘고 블로킹 읽기 중 취소가 다음 바이트까지 늦는다. (C) std + rustls 직접 구현 — 길다 → 기각.
- **포기하는 것**: 호출마다 런타임을 만드는 비용(밀리초, AI 호출 수십 초에 비해 무시) [추정].
- **되돌리기 비용**: 낮음. `client.rs` 한 파일 안의 일이다.

## V-6 OAuth 루프백 (~~ChatGPT 127.0.0.1 / ~~OpenRouter localhost 하나, 2026-12-15 ChatGPT 연결 없앰)
- **결정**:
  - 수신기 `ai/auth/loopback.rs`: std `TcpListener` 비차단(200ms 폴링으로 취소·마감 확인). 요청 줄·헤더 8KiB 까지. 지정 경로가 아니면 404 후 계속 대기(favicon 등). 지정 경로 첫 요청 하나만 처리하고 정적 HTML(외부 자원 없음·`Cache-Control: no-store`)을 준 뒤 닫는다. **HTTP 서버 크레이트는 쓰지 않는다**(요청 줄 파싱 직접 구현, 약 60줄).
  - ~~ChatGPT: `127.0.0.1:0` 에 묶어 OS 가 고른 포트로 redirect `http://127.0.0.1:<포트>/auth/callback`(localhost 대체 금지·포트만 바뀜 [실측 s55-terms]).~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄)
  - OpenRouter: `127.0.0.1:0` 에 묶은 뒤 같은 포트로 `[::1]` 도 묶어 본다(실패 무시, 실패하면 v4 만 받는다). callback `http://localhost:<포트>/callback` 하나. ~~둘을 통일하지 않는다(메인 결정 2026-12-10).~~ [실측 2026-12-15 공식 문서] localhost 는 모든 포트 허용, 127.0.0.1 언급 없음 → localhost 유지. 거절 때 state 가 오지 않아 무시 → 취소·마감으로 끝남(2026-12-15 사용자 확정).
  - PKCE `ai/auth/pkce.rs`: verifier 32바이트 난수(getrandom) → base64url, challenge = SHA-256(sha2, 기존 의존) → base64url. state ~~·nonce~~ 16바이트. base64 는 `base64` 0.22 를 직접 의존으로 쓴다(이미지 본문 base64·JWT 해독과 공용).
  - 검사: state 를 먼저 본다 — 없거나 틀리면 그 요청은 404 처럼 무시하고 계속 기다린다(위조 콜백 방어, 2026-12-15 사용자 확정). state 가 맞을 때만 `error=access_denied` → 조용히 `로그인 필요`, 그 밖 `error`·`code` 없음 → E_LOGIN, 아무것도 저장 안 함. 연결마다 읽기 300ms(말없는 연결이 콜백을 막지 않게, 메인 결정 2026-12-15), 응답 헤더에 `no-store`·`default-src 'none'`·`no-referrer`·`nosniff`. ~~ChatGPT 는 ID 토큰의 서명(JWKS)·iss·aud(발급 client id)·exp·nonce 를 검증한다(2026-12-10 사용자 확정, `ring` 사용).~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄). OpenRouter 는 state·code_verifier 만.
  - 10분 마감·취소: 세션은 전역 하나 [제안], 화면은 다른 로그인 버튼을 끈다. 마감·취소면 수신기를 닫고 `로그인 필요` 로 돌아간다.
  - 포트를 못 열면 E_LOGIN `로그인 창을 열지 못했습니다`.
  - **브라우저 열기**: `platform::open_url(url)` 신설. Windows 는 `ShellExecuteW`(windows-sys `Win32_UI_Shell` 기능 추가, `cmd /c start` 는 `&` 해석 문제로 금지), Linux 는 `xdg-open`(`prepare_child` 로 AppImage env 정리, T1.7). 호출 전 `ai/links.rs` 허용 목록(https + 허용 호스트)으로 검사. 화면은 URL 을 넘기지 않고 **고정 대상 이름**(`usage`·`usage:<API 키 연결>`·`install:<연결>`·`source`·`login:<연결>`)만 넘긴다.
- **대안**: (B) tauri-plugin-opener — ai 가 tauri 를 모르므로 boot 경유 함수 포인터가 필요하다. 직접 구현이 짧다(약 30줄). (C) 고정 포트 — 충돌 때 로그인을 못 한다 → 기각.
- **포기하는 것**: `::1` 묶기가 실패하는 환경에서는 v4(127.0.0.1)만 받는다. ~~`::1` 만 쓰는 환경에서 ChatGPT 콜백이 동작하지 않을 수 있다(문서가 127.0.0.1 을 강제함).~~
- **되돌리기 비용**: 낮음. 저장 데이터와 관계없다.

## V-7 CLI 로그인·로그아웃 프로세스
- **결정**(`ai/auth/cli_login.rs`):
  - 인자 고정: 로그인 claude `auth login`·codex `login`, 로그아웃 claude `auth logout`·codex `logout`. agy 는 단계 7 실측 전까지 버튼 없이 터미널 명령 안내만. 권한 우회 플래그 없음(테스트로 고정).
  - `다른 계정으로 로그인` = 확인 뒤 로그아웃 → 로그인을 한 세션에서 차례로(2026-12-10 사용자 확정). `auth login` 만으로 계정이 바뀌는지는 [모름].
  - env: `exec.rs` 의 상속 env 정리(`KNOWN_KEY_ENVS` 17개 제거, `CLAUDE_CODE_OAUTH_TOKEN` 유지)를 **같은 함수**로 쓴다(`configure` 를 `pub(super) fn base_command(program, cwd) -> Command` 로 빼서 공유). 키 env 는 넣지 않는다. `BROWSER`·`DISPLAY` 는 그대로. cwd 는 임시 작업 폴더.
  - 프로세스: stdin 은 파이프로 **열어 둔다**(코드 붙여넣기용). stdout·stderr 는 줄 단위 읽기 스레드 2개, 합쳐 64KiB 까지 보관.
  - 주소 읽기: 출력 줄의 토큰 중 `https://` 로 시작하고 호스트가 그 CLI 허용 목록(claude: `claude.ai`·`claude.com` 정확 일치 [실측 s55-terms], codex: `auth.openai.com` [추정 — 공개 코드 확인 2026-12-14, 실제 출력은 P30])에 들고 4096자 이하인 **첫 번째** 주소만 `url` 이벤트로 보낸다. 토큰은 공백과 제어 문자로 자르고, 앞에 붙은 색·링크 제어 문자열은 건너뛴다(메인 결정 2026-12-14). 아니면 보내지 않는다(화면은 `열기`·`복사` 를 숨김).
  - 코드 넘기기: `settings_login_code(conn, code)` → 1~2048자·공백·제어 문자 없음 검사 → stdin 에 `code\n`(여러 번 허용). 코드는 로그·오류에 넣지 않는다.
  - 끝: 종료 코드 0 → 그 행만 상태 재확인 → `finished`. 0 아님 → `failed`(`로그인하지 못했습니다` + `다시 시도`). 10분 마감·취소 → `kill_tree`. 앱 종료(`RunEvent::Exit`) 때 남은 세션도 `kill_tree`.
  - 재확인 범위(메인 결정 2026-12-14): 성공뿐 아니라 실패·취소·마감에도 재확인하고 그 결과를 싣는다. `다른 계정으로 로그인` 은 로그아웃을 먼저 하므로, 뒤가 끊기면 카드가 `연결됨` 으로 남기 때문이다. 재확인은 3초 캐시와 이미 도는 확인을 쓰지 않는다(옛 결과). 재확인(최대 11초)은 취소·앱 종료를 막지 않는 곳에서 돌린다.
  - 동시 로그인은 앱 전체에서 하나(V-6 과 같음, 메인 결정 2026-12-14). 도는 중의 두 번째 시작은 명령 경계에서 거르고, 화면은 다른 로그인 버튼을 끈다.
  - 로그아웃은 30초 마감 [제안] 뒤 상태 재확인. 확인창은 화면 몫.
  - '브라우저를 띄울 수 없음' 판별은 하지 않는다(claude 는 늘 주소를 출력 [실측]). 콘솔·터미널 창 안내는 없다(2026-12-10 사용자 확정).
- **대안**: (B) 보이는 콘솔·터미널 창 — 사용자가 기각(2026-12-10). (C) exec.rs 를 장기 프로세스로 확장 — exec 는 '한 번 실행 후 출력 수집' 계약(285줄 [실측])이라 섞으면 얽힌다 → 분리.
- **포기하는 것**: Windows 에서 CLI 가 파이프 stdin 을 받아들이는지 [모름](단계 7).
- **되돌리기 비용**: 낮음.

## V-8 이미지 축소 (긴 변 2048px)
- **결정**: 순수 함수 `popeditor_render::image_fit(bytes, kind, max_edge, max_pixels) -> Result<(Vec<u8>, ImageKind), FitError>` 를 `crates/render/src/image_fit.rs` 에 둔다(I/O 없는 크레이트라 테스트가 쉽다).
  - 디코드: PNG `png`, JPEG `zune-jpeg`(둘 다 잠금 파일에 있음 [실측]). 디코드 전에 각 디코더의 헤더 읽기(png `read_header_info`·zune `decode_headers`)로 픽셀 수를 보고 상한(4천만, 호출부가 limits.json 값을 넘김 — 보안 검토 반영, 메인 결정 2026-12-10)을 넘으면 거부. 디코드 결과 크기가 헤더와 다르면 거부. JPEG EXIF 방향은 픽셀에 적용하고 EXIF·ICC 는 사본에 넣지 않음(메인 결정 2026-12-10).
  - 축소는 **직접 구현**(면적 평균 박스 필터, RGBA8, 약 50줄). 원본 바이트를 그대로 돌려주는 건 긴 변 2048 이하 + JPEG 방향 1 + 메타데이터 없음일 때만. 메타데이터(JPEG APP1·APP2·APP13·COM, PNG eXIf·tEXt·zTXt·iTXt·iCCP·tIME)가 있거나 구조가 이상하면 같은 크기로 다시 인코딩해 빼 낸다 — 위치 정보가 AI 회사로 가지 않게(메인 결정 2026-12-10). 다시 인코딩한 PNG 는 8비트, APNG 는 첫 프레임만, CMYK JPEG 는 RGB 로.
  - 인코드: PNG → PNG, JPEG → JPEG 품질 85 [제안]. JPEG 인코더 `jpeg-encoder` 를 새로 넣는다(라이선스 (MIT OR Apache-2.0) AND IJG — 배포물 오픈소스 고지에 IJG 출처 표기, 메인 결정 2026-12-10).
  - 호출: `ai/http/image.rs` 가 요청 본문을 만들 때. 그 뒤 연결별 한도 검사: Anthropic 이미지당 base64 10MB · Google 요청 전체 20MB · OpenAI~~·ChatGPT~~ 요청 512MB 안 [실측 s55-terms]. 넘으면 E_FILE_SIZE(그 파일 이름). 원본은 건드리지 않는다.
  - CLI 연결은 지금처럼 경로로 넘기고 축소하지 않는다(메인 결정 2026-12-10 M5).
  - SVG 첨부는 HTTP 연결에도 글 설명으로 대체한다. PNG 변환은 안 한다(2026-12-10 사용자 확정).
- **의존 변경**: `ai → render`(순수 크레이트) 간선을 baseline D3 표에 더한다.
- **대안**: (B) `image` 크레이트 — 의존이 커진다. (C) `fast_image_resize` — 디코드·인코드가 따로라 이득이 적다. (D) jobs → assets 가 사본을 만들어 ai 에 넘기기 — 연결별 한도는 ai 정책인데 jobs 가 알아야 한다 → 비권장.
- **포기하는 것**: 박스 필터는 고급 리샘플러보다 약간 무르다. AI 입력 용도라 충분하다고 본다 [추정].
- **되돌리기 비용**: 낮음.

## V-9 모델 목록 조회·캐시
- **결정**:
  - 표현(메인 결정 2026-12-15, 아래 `String` 문구를 대신함): `ModelChoice` 는 `&'static str` + Copy 그대로 두고, 조회한 ID 는 ai 등록부(`ai/fetched.rs`)가 중복 없이 한 번만 고정해 둔다(개수 상한). `validate`·`normalize` 는 HTTP 연결에서만 고정 목록 ∪ 등록부를 보고 CLI 는 고정 목록만(argv 보장). `models-cache.json` 은 설정 파일을 읽기 전에 등록부에 넣는다(읽기 정규화가 목록 밖 모델을 기본값으로 바꾸므로). 조회 모델 강도는 HTTP 강도 전송 발주로 미룸, HTTP 기본 모델은 고정 목록 첫 모델~~, ChatGPT 조회는 P21 토큰 뒤~~(2026-12-15 ChatGPT 연결 없앰)
  - 고정 목록은 데이터 파일 `src-tauri/src/ai/catalog.json`(`include_str!`)에 둔다(연결별 모델 ID·짧은 이름표·지원 강도). `ai/catalog.rs` 가 읽고 검증한다. 모델 갱신 = 데이터 파일 한 곳.
  - `ModelChoice` 규칙: **CLI 연결은 지금처럼 고정 목록만**(argv 로 가므로 `&'static str`). **HTTP 연결은 `String`**(JSON 본문에만). 허용 = 고정 목록 ∪ 마지막 조회값, 문자 규칙 1~128자 `[A-Za-z0-9._:/-]`(F12 무결성).
  - 조회(`ai/http/models.rs`): anthropic·openai `GET /v1/models` · google `GET /v1beta/models`(generateContent 지원만 [추정]) · ~~chatgpt `GET /v1/models` 중 `visibility=="list"`~~ · openrouter `GET /api/v1/models` 중 가격이 문자열 `"0"` 이고 `"-1"`(동적 라우터)이 아닌 것 ∩ 고정 무료 목록.
  - **키 연결의 조회 목록 거르기**: 고정 목록과 같은 계열 접두(`claude-`·`gpt-`·`o`·`gemini-` 등)만 더한다(2026-12-10 사용자 확정).
  - **상한**: 10초·1MiB·500개. **OpenRouter 만 2000개·4MiB**(실측 518개 [실측 s55-terms], 2026-12-10 사용자 확정). 넘거나 실패하면 고정 목록 + 회색 안내. 문자 규칙 밖 ID 는 버린다.
  - 마지막 조회값은 파일에 남긴다: `models-cache.json`(settings 소유, 원자적 쓰기, `{v:1, lists:{<연결>:{at, ids:[..]}}}`, 1MiB 상한). 손상이면 지우고 고정 목록으로 간다. 이렇게 하면 조회로 고른 모델이 재시작 뒤에도 '목록 안'으로 남는다(T12.25).
  - 조회 시점: 설정 AI 절을 처음 열 때(세션당 연결마다 1회)·`다시 확인`·키 저장·로그인 직후. 앱 시작 때는 하지 않는다(~~ChatGPT 갱신 토큰 회전을 줄임~~ → 2026-12-15 ChatGPT 연결 없앰으로 이 이유는 없어짐, 동작은 그대로).
  - 강도: 고정 표에 있는 모델만 지원 강도를 보인다. 조회로 더해진 모델은 `지원 안 함`.
- **대안**: (B) 메모리 캐시만 — 재시작 뒤 조회 모델이 '목록 밖'이 되어 기본값으로 실행되거나, 시작 때 조회(네트워크 ~~4회·ChatGPT 회전~~ 4회)가 필요하다. (C) settings.json 에 저장 — 파일 상한 64KiB [실측 store.rs:23] 에 걸린다 → 기각.
- **포기하는 것**: 캐시 파일 하나가 는다(D5 소유 목록에 추가).
- **되돌리기 비용**: 낮음(캐시는 지워도 된다).

## V-10 화면 — 상단 탭 줄·큰 설정 창·테마·연결 칩
- **상단 탭 줄(shell)**: `Sidebar.*` 3개를 지우고 `TopNav.tsx`(+css·test)로 바꾼다. 왼쪽 6개 화면은 아이콘+이름, 오른쪽 끝은 설정. 메뉴 접기와 localStorage `pe_menu` 는 없앤다. 등록표 `screens.ts` 는 그대로. 설정은 화면 전환이 아니라 창(오버레이)이다.
- **큰 설정 창(features/settings 확장, 새 feature 없음)**: 목업이 `#veil` + `#settings` 오버레이 구조 [실측 prototype/settings-ai.html]. **앱 창 안 큰 모달**로 한다(별도 OS 창 아님). 절 = AI·일반·정보. `스킬` 절은 5.5 에서 숨기고 5.6 에서 추가(2026-12-10 사용자 확정).
  - 새 파일: `SettingsWindow.tsx`·`AiSection.tsx`·`SubCard.tsx`·`KeyCard.tsx`·`FreeCard.tsx`·`GeneralSection.tsx`·`AboutSection.tsx`·`loginStore.ts`·`generalStore.ts`. 지울 파일: `SettingsDialog.tsx`·`ProviderRow.tsx`.
- **테마**: `ui/tokens.css` 에 `[data-theme="light"]` 한 벌(`color-scheme: light`, ui.md 표), `@media` 는 쓰지 않는다. `shell` 의 훅 `useGeneralAttrs`(app/src/shell/useGeneralAttrs.ts)가 `<html>` 에 `data-theme`(dark·light)를 단다. 저장 값이 system 이면 `matchMedia('(prefers-color-scheme: dark)')` 를 구독해 OS 값으로 dark·light 를 골라 달고, OS 가 바뀌면 바로 반영하며, 언마운트하거나 명시 테마로 바꾸면 구독을 푼다. 대화 글자 크기는 인라인 `--chat-font` 가 아니라 `data-chat-font`(small·medium·large) 속성을 달고, px(13·14·16)은 tokens.css 가 정한다. 시작 값은 `settings_get` 응답의 general(aiStore 가 받은 응답을 쓰고 따로 부르지 않음)이고, 저장 성공 값이 우선이다. (2026-12-15 메인 결정, 구현에 맞춤)
  - OS 제목줄 색은 백엔드가 맞춘다. boot 가 창을 만들 때 settings 의 테마로 `theme(Some(Dark|Light)|None)`, `settings_set_general` 이 `window.set_theme` 를 부른다. **화면 capability 는 늘리지 않는다.**
  - WebKitGTK 가 시스템 밝기를 `prefers-color-scheme` 로 넘기는지·바뀔 때 바로 따라가는지는 [모름] → P1. 안 되면 대안: Rust `WindowEvent::ThemeChanged` → 이벤트 → ipc `onThemeChanged` → `data-theme-os` 속성.
- **맞춤법**: 편집기 대화 입력칸 textarea 에 `spellCheck={general.spellcheck}`. WebKitGTK 사전 [모름] → P1. 안 되면 켬이어도 아무 일이 없다(오류 없음).
- **연결·모델 칩 공용 부품**: `features/settings` 에 `ConnChip.tsx`·`ConnPopover.tsx`·`connChoice.ts`(순수)·~~`PlanUsageLine.tsx`·`ChatgptNotice.tsx`~~(2026-12-15 ChatGPT 연결 없앰, F12 첫 줄) 를 index 로 공개한다. generate·editor 는 이것만 쓴다. 지울 파일: `ProviderField.tsx`·`ModelEffortField.tsx`·`Fields.module.css`, editor `ModelChip.tsx`. 위치 근거: F2/F12 표시 소유자가 settings 다.
- **대안**: (B) 설정을 shell 의 화면 하나로 — 생성 진행 중 설정 확인이 어렵다. (C) 별도 Tauri 창 — 창 capability·상태 동기화가 필요 → 기각. (D) 칩을 새 feature `features/conn` 으로 — settings 와 같은 상태(`useAiOverview`)를 써서 순환 위험 → 비권장.
- **포기하는 것**: features/settings 가 가장 큰 feature 가 된다(약 2,000줄 [추정]). 도입 조건: 파일 30개를 넘으면 `cards/`·`chip/` 하위 폴더로 나눈다.
- **되돌리기 비용**: 낮음(화면).

---

## 공개 명령 표 (IPC, 같은 릴리스 안 계약 — 호환 기간 없음)
| 명령 | 상태 | 요청 | 응답 / 이벤트 |
|---|---|---|---|
| `settings_get` | 모양 변경 | — | `AiOverview{conns[7]{id, group, transport, state?(구독만 9종, 키·무료는 null), lamp?(gray·blue·green·yellow·red), auto, direct, keyLast4?, keyLocked, imageInput, choice{model?, effort?, models[], efforts[]}}, order[구독 3], disabled[], auto?(자동 대상 id, 없으면 null), connBadge{state:checking·conn·none, dots[{id, lamp}]}, keyLocked, usage{subUsage, usageDisplay, usageFormat, usageHidden}(F13), modelsFailed[], general{theme, chatFont, spellcheck, autoUpdate}}`(disabled·auto·connBadge·keyLocked 는 `BoardDto` 를 `#[serde(flatten)]` 해 최상위. 옛 칸 rows·badge·defaultProvider 는 화면 발주 뒤 지움. 설계의 subs·keys·free·choiceDefaults 는 conns·order·disabled·choice 로 대체됨. ~~chatgpt{noticeSeen}~~ 칸은 2026-12-15 ChatGPT 연결 없앰) (2026-12-15 코드에 맞춤) |
| `settings_recheck` | 유지 | — | `AiOverview`(+ 모델 조회 트리거) |
| `settings_set_order` | 값 변경 | `order: ~~string[4]~~ string[3]`(구독 id, 중복·누락 E_FORMAT) | `AiOverview` |
| `settings_set_enabled` | 새 | `provider, enabled: bool`(구독만) | `AiOverview` |
| `settings_set_auth` | **삭제** | — | — |
| `settings_save_key` · `settings_delete_key` | 값 변경 | `provider: anthropic|openai|google`, `key` | `AiOverview` |
| `settings_unlock_keys` | 유지 | — | `AiOverview` |
| `settings_set_model` | 값 변경 | `provider: <연결 id>, model|null, effort|null` | `AiOverview` |
| `settings_refresh_models` | 새 | `provider` | `AiOverview` |
| `settings_login` | 새 | `provider: claude|codex|~~chatgpt|~~openrouter, switchAccount: bool, onEvent: Channel` | 즉시 `()`. 이벤트 `started` → `url{url}`(CLI, 허용 호스트만) → `finished{overview}` / `failed{code, params}` / `cancelled` / `timedOut` |
| `settings_login_cancel` | 새 | `provider` | `()` |
| `settings_login_code` | 새 | `provider: claude|codex, code` | `()`(1~2048자·공백 없음, 밖이면 E_FORMAT) |
| `settings_logout` | 새 | `provider`(CLI = CLI 로그아웃, ~~chatgpt = 폐기+키링 삭제,~~ openrouter = 키링 삭제) | `AiOverview` |
| ~~`settings_ack_notice`~~ | ~~새~~ | ~~`notice: "chatgptFirstUse"`~~ | ~~`()`~~ → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄), 명령 없음 |
| `settings_set_general` | 새 | `{theme, chatFont, spellcheck, autoUpdate}`(목록 밖 E_FORMAT) | `General`(+ 창 테마 적용) |
| `settings_usage` | 새(F13) | `provider: claude|codex|agy|openrouter, force: bool` | `UsageRow{provider, windows[{kind: fiveHour|weekly|modelWeekly|freeToday, model: 이름|null, usedPercent: 0~100(반올림 전), resetsAt: RFC3339|null, used: 수|null, limit: 수|null}], plan: 글자|null, fetchedAt: RFC3339|null, error: null|failed|denied|limited|outdated|keyLocked, deferred: bool, hidden: bool}`(hidden=true 는 API 키로 로그인한 Codex — 화면이 그 연결을 뺌, 2026-12-15 사용자 확정. 원문 없음. 쓸 수 있는 옛 값이 있으면 windows 와 error 가 함께 옴. CLI 로 시안을 만들거나 로그인·로그아웃이 도는 동안 CLI 조회(Claude·Codex app-server·Antigravity)는 하지 않고 deferred=true 와 보관 값을 주며(HTTP 조회 — Codex 토큰·OpenRouter — 는 그대로 함, 그 연결에 이미 도는 조회가 있으면 기다리지 않고 보관 값+deferred, 메인 결정 2026-12-15), 화면이 10초마다 다시 물음. 이미 도는 조회는 뒤에 시작한 생성을 막지 않아 잠깐 겹칠 수 있음, 로그인·로그아웃은 그 연결의 조회를 취소 — 메인 결정 2026-12-14). 연결마다 따로 불러 느린 CLI 가 다른 값을 막지 않게 |
| `settings_set_usage` | 새(F13) | `{subUsage, usageDisplay, usageFormat, usageHidden}`(목록 밖·중복 E_FORMAT) | 저장된 값 |
| `settings_open_link` | 새 | `target: "usage"|"usage:<API 키 연결>"|"source"|"install:<연결>"|"login:<연결>"` | `()`(모르는 대상 E_FORMAT, 화면은 URL 을 넘기지 않음) |
| `jobs_generate` | 값 변경 | `provider: "auto"|<연결 id>`, `choice?`, **`authOverride` 삭제** | `failed{code, params, retryOther: <연결 id>|null}`(**`retryKey` 삭제**) |
| `jobs_edit` | 값 변경 | `provider: <연결 id>`(auto 불가 유지), **`authOverride` 삭제** | `edited{provider,…}` 그대로 |
| `update_check` | 유지 | — | `지금 확인` 이 그대로 부른다. 자동 확인은 shell 이 `general.autoUpdate` 를 보고 부를지 정한다(update 모듈은 settings 를 모름) |

- 키·토큰을 화면으로 내려보내는 명령은 없다. `url` 이벤트는 CLI 가 출력한 공개 인가 주소뿐이다(state 포함, 비밀 아님 [추정]).
- 명령 수가 15개를 넘어 baseline D1 의 자동 생성(tauri-specta) 도입 조건은 이미 충족돼 있다. 이번 단계에는 넣지 않고 도입 조건을 "TS/Rust 타입 불일치 결함 1건"으로 좁힌다 [제안].

## 데이터 소유권 (D5 추가)
- `settings.json`(v2) · `settings.json.bak`(v1 원본, 첫 v2 저장 때) · `models-cache.json`(버려도 됨) — 모두 settings 소유.
- 키링 `popeditor:{claude,codex,google,openrouter~~,chatgpt~~}` — 쓰기·삭제는 ai(keys~~·tokens~~), 명령 경계는 settings.
- project.json `lastProvider` — 형식 불변, 값 = 연결 id.

## 모듈 경계·의존 변경 (baseline·structure 갱신 대상)
| # | 바뀌는 것 | 지금 | 바뀐 뒤 |
|---|---|---|---|
| B1 | ai 외부 I/O | CLI 프로세스만 | + HTTPS·루프백 수신(ai/http·ai/auth 안에서만, 사용량 조회 F13 의 전송도 ai/http client 로) + Codex 토큰 파일 읽기(ai/usage 안에서만) |
| B2 | ai 의존 | platform·redact·error·chrono | + render(image_fit)·reqwest·tokio·base64·ring |
| B3 | settings 역할 | settings.json + settings_* | + 로그인 세션 명령·모델 캐시 파일·링크 열기·일반 항목 |
| B4 | platform | 자격 증명·프로세스·폴더 | + `open_url` |
| B5 | boot | 창 생성 | + 창 테마(settings 읽기) |
| B6 | shell | 사이드바·접기·localStorage | 상단 탭 줄, localStorage 없음 |
| B7 | jobs | `authOverride`·`retryKey` | 없앰, provider = 연결 id |
| B8 | ai 폴더 | 평평한 17파일 [실측] | `ai/http/`·`ai/auth/` 하위 폴더(안내 파일 각 1개) |

- 새 가로 의존(기능 모듈끼리)은 0 이다. projects·core 는 바꾸지 않는다. 화면 의존 방향 `shell → features → (ipc, ui, canvas, domain)` 은 그대로다.

## 의존 표 (새·직접 의존 크레이트)
라이선스는 Cargo.toml 주석이 아니라 이 표에 적는다(메인 결정 2026-12-10). 새로 내려받는 크레이트 수는 P1 에서 확정한다.

| 크레이트 | 용도 | 라이선스 | 비고 |
|---|---|---|---|
| `reqwest` 0.13 | HTTPS 클라이언트(V-5) | MIT OR Apache-2.0 | 잠금 파일에 이미 있음 [실측], 직접 의존으로 승격 |
| `tokio` | current-thread 런타임·타이머(V-5) | MIT | 잠금 파일에 이미 있음 [실측], 기능 `rt`·`time`·`macros` |
| `base64` 0.22 | PKCE·이미지 본문·JWT(V-6) | MIT OR Apache-2.0 | 잠금 파일에 이미 있음 [실측] |
| `sha2` | PKCE challenge | 기존 의존 | 새로 늘지 않음 |
| `getrandom` | PKCE·state 난수(~~nonce~~) | MIT OR Apache-2.0 [실측 P1] | |
| ~~`ring`~~ | ~~ID 토큰 JWKS 서명 검증(V-6)~~ | Apache-2.0 AND ISC [실측 P1] | ~~잠금 파일에 있음~~ → 2026-12-15 ChatGPT 연결 없앰, 직접 의존에서 뺌(5a248a3) |
| `png` | 이미지 디코드·인코드(V-8, render) | MIT OR Apache-2.0 | 잠금 파일에 있음 [실측] |
| `zune-jpeg` | JPEG 디코드(V-8, render) | MIT OR Apache-2.0 OR Zlib | 잠금 파일에 있음 [실측] |
| `jpeg-encoder` | JPEG 인코드(V-8) | (MIT OR Apache-2.0) AND IJG [실측 P1, 0.7.1] | 새 크레이트, 의존 없음 [추정] |
| `windows-sys` 기능 `Win32_UI_Shell` | `ShellExecuteW`(V-6) | 기존 의존 | 기능만 추가 |

## [모름] 표
| [모름] | 확인 |
|---|---|
| reqwest 직접 의존 때 새 크레이트 수·기능 | P1 |
| jpeg-encoder·ring·getrandom 라이선스·의존 | P1 확인 끝(2026-12-10, docs/nav-drafts/s55-terms.md), imagesize 는 쓰지 않음(P12) |
| ~~OpenAI discovery 주소·authorize/token/revocation/jwks endpoint·ID 토큰 alg·계정 종류 claim~~ | → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄) |
| ~~ChatGPT preview 제한 세부·한국어 버튼 표기 허용~~ | → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄) |
| OpenRouter 127.0.0.1 콜백 허용 | P1 |
| 방언별 끝 이벤트·구조화 출력 칸·한도 오류 문자열 | P1 (가짜 서버 시나리오에 반영) |
| codex `login` TTY 없이 동작·주소 호스트(`auth.openai.com` 추정)·로그아웃 출력·코드 붙여넣기 칸이 쓸모 있는지 | 개발 기계에 미설치 → P30 또는 단계 7 (그 전까지 claude 실측과 같은 처리로 가정) |
| `claude auth login` 이 이미 로그인된 상태에서 계정을 바꾸는지·완료 뒤 스스로 끝나는지 | P1 / P30 실제 확인. 바뀐다면 로그아웃 없이 바꾸는 방식을 사용자에게 다시 묻는다 |
| [실측 2026-12-15, Linux agy 1.5.31] 로그아웃 상태 `-p` 는 브라우저 로그인을 시작함 → 상태 확인은 `agy login --status`(로그아웃 때 0초에 종료 1, 로그인 상태는 종료 0 — 저장된 토큰으로 조용히 인증, 둘 다 브라우저 안 엶)로 바꿈. 남은 것: 로그아웃 상태 `agy usage` 와 생성 `-p` 가 브라우저를 여는지, `-p` 가 값을 받아 지금 생성 인자가 깨지는지 | 단계 7 또는 agy 설치 기계, **배포 전 필수** |
| agy `login --no-browser` 로 로그인 버튼을 만들 수 있는지(주소 `accounts.google.com`, 코드 입력 뒤 stdin 닫기) | 단계 7 |
| Windows codex 가 로그인 뒤에도 안 끝나는지 | 단계 7 |
| WebKitGTK `prefers-color-scheme`·OS 변경 즉시 반영 | P1 (안 되면 ThemeChanged 대안) |
| WebKitGTK textarea 맞춤법 사전 | P1 |
| WebKitGTK `navigator.clipboard.writeText`(로그인 주소 `복사`) | P1 (안 되면 읽기 전용 입력칸 선택으로 대체) |
| ~~ChatGPT 갱신 토큰 길이~~ | → 2026-12-15 ChatGPT 연결 없앰(F12 첫 줄) |
| Windows 자격 증명 2560바이트 실제 거부·토큰 저장 | 단계 7 |
| Windows 에서 CLI 가 파이프 stdin 으로 코드를 받는지 | 단계 7 |
| Linux 시스템 프록시 env 아래 reqwest 동작 | P30 (가능하면) / 단계 7 |
| `::1` 만 쓰는 환경의 OpenRouter localhost 콜백 | P18 테스트(이중 묶기) + P30 |

## 손대지 않는 것
crates/core(`lastProvider` 형식 포함)·projects · jobs 의 attempts·apply_ops·`ai::run::run` 시그니처 · ai 의 CLI 어댑터(claude·codex·agy.rs)·discover·workdir · tauri.conf.json CSP·capabilities(새 권한 없음) · fonts·presets·templates·assets·canvas·domain·update.
