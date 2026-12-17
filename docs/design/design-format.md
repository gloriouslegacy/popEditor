# design-format 시안·프로젝트·프리셋·템플릿 저장 형식
상태: 확정      날짜: 2026-12-04

## 조건

- 명세 공통 "시안": 요소(텍스트·이미지·도형) 목록, 요소마다 X·Y·W·H·회전·색·폰트(패밀리+굵기)·글자 크기·겹침 순서. px, 원점 캔버스 왼쪽 위, 캔버스 = 프리셋 너비×높이.
- F3(프리셋 입력 칸) · F4(템플릿 = 배치·스타일, 텍스트 자리표시, 이미지 자리만) · F5(AI 가 요소 목록 생성, 브랜드 킷·로고 위치) · F6(E_BAD_RESPONSE, 형식 오류 1회 자동 재요청) · F7(없는 요소 가리킴 → 그 변경만 무시, 변경 요약) · F8(입력 범위) · F9(같은 값으로 출력) · F10(`projects/<내부 ID>/`, 손상 격리, 균일 맞춤) · F11(패밀리+굵기, 라이선스 플래그).
- baseline D2(`domain` TS = Rust serde 거울) · D3(`domain` 은 serde 만, F3 에 `crates/core` 분리) · D4(시계·난수는 인자) · D5(데이터 소유권, 파일마다 `"v"`, 확장→전환→축소, `.bak`) · D6(카탈로그 공유 JSON 패턴).
- V4 템플릿·프리셋은 데이터로만 추가 · V2 입력 종류 증가(S9 CSV 일괄은 화면 없이 시안을 만든다) · S7 히스토리(2단계, 스냅샷).

## 결정

### F1 형식의 원천과 공유 — 지금 도입(단계 2 첫 발주)
- **원천 = Rust 타입**(`app/src-tauri/crates/core`, 패키지 `popeditor-core`, lib `popeditor_core` — `core` 는 Rust 내장 크레이트 이름이라 쓰지 않음). serde, 필드 이름 camelCase, 요소 종류는 `kind` 태그.
- **TS 타입은 생성**(2026-12-04 사용자 승인): `ts-rs` 를 core 의 dev-dependency 로 두고 `#[cfg_attr(test, derive(TS))]` — `cargo test` 가 `app/src/domain/gen/*.ts` 를 만든다. 생성물은 커밋. 완료 기준에 "생성물과 커밋본이 다르면 실패하는 테스트" 포함(API 가 안 되면 reviewer 가 `cargo test` 뒤 diff 확인으로 대체) [추정: ts-rs 의 문자열 export API].
- baseline D1 의 명령 자동 생성(tauri-specta) 조건과는 별개다 — 이것은 **저장 데이터 타입**만. tauri-specta 를 도입하면 derive 를 specta 로 바꾼다(core 한 곳).
- **수치 한계 = `app/shared/limits.json`** 단일 원천(F3·F8 범위, 개수 상한). Rust `include_str!`, TS JSON import — `messages.ko.json` 과 같은 패턴.
- **검증 책임**: 권위 = Rust core(`validate_*` 순수 함수, 저장 명령이 다시 검사). 화면은 limits.json 으로 즉시 범위 검사(E_RANGE·E_REQUIRED)만. 그 밖 규칙(파일명 토큰·금지 문자·타일 경고·5080mm·중복 이름)은 Rust 전용 — 화면은 `presets_validate` 같은 명령으로 받는다(두 언어 중복 금지). 예외 1개: 안전 여백 침범 판정(F8 실시간 표시)은 TS·Rust 양쪽에 두고 공유 fixture(`app/shared/fixtures/`)로 같은 결과를 검사.
- **양쪽 공유 fixture**: `app/shared/fixtures/design/v1/*.json` — Rust 는 역직렬화·검증, TS 는 타입 가드 테스트. 형식 버전마다 영구 보관(마이그레이션 테스트 입력).

### F2 시안(Design) JSON — 지금 도입. **되돌리기 어려움(저장 데이터 형식)**
```json
{ "v": 1,
  "canvas": { "w": 1080, "h": 1920, "background": "#FFFFFF" },
  "elements": [
    { "id": "a1b2c3d4", "kind": "text", "role": "title",
      "x": 90, "y": 200, "w": 900, "h": 120, "rotation": 0,
      "text": "봄 시즌 세일", "font": { "family": "Pretendard", "weight": 700 },
      "size": 96, "color": "#111111", "align": "center", "lineHeight": 1.25 },
    { "id": "…", "kind": "image", "role": "product", "x": 0, "y": 0, "w": 1080, "h": 1080, "rotation": 0,
      "src": "<sha256 64hex>.png", "fit": "cover" },
    { "id": "…", "kind": "shape", "geom": "rect", "x": 0, "y": 1700, "w": 1080, "h": 220, "rotation": 0,
      "fill": "#E60012", "stroke": null, "radius": 0 } ] }
```
| 항목 | 결정 | 이유 |
|---|---|---|
| 좌표 | x·y = **회전 전** 상자의 왼쪽 위, 정수 px(i32). w·h 정수 px ≥1 | F8 정수 입력, 왕복 결정성 |
| 회전 | 도(°), 시계 방향, **상자 중심 기준**, 소수 2자리, [0,360) 정규화 | CSS `transform-origin:center`·PDF 행렬과 같은 의미 |
| 겹침 순서 | **배열 순서**(0 = 맨 아래). `z` 필드 없음 | 중복·빈 번호 불가능, 2단계 순서 변경 = 배열 이동 |
| 색 | `#RRGGBB` 대문자 문자열. 투명도 없음 | F3·F8 HEX 그대로. 투명도는 도입 조건 S4 풀 편집기(v 올림 없이 선택 필드 추가) |
| 텍스트 | 요소 하나 = 스타일 하나(혼합 스타일 없음). `align` left/center/right, `lineHeight` 배수(기본 1.25, 범위 limits `lineHeightMin`~`lineHeightMax` = 0.8~3.0, 메인 결정 2026-12-09), 세로 정렬 위쪽, 자르지 않음 | F8 속성 8종만. 부분 스타일은 도입 조건 S4 풀(선택 필드 `runs` 추가로 확장) |
| 텍스트 h | **최소 높이**. 내용이 넘치면 화면 편집 때 h 를 내용 높이로 늘려 저장(F8). 출력은 h 와 무관하게 전부 그림 | 출력이 h 오차에 흔들리지 않음 |
| 이미지 | `src` = 자산 키(F4) 또는 `null`(빈 자리, 템플릿). `fit` cover/contain/fill(기본 cover) | 템플릿 "자리만" 표현 |
| 도형 | `geom` rect(`radius`)·ellipse·line(상자 세로 중앙의 가로선, 각도는 rotation)·path(`d`, 요소 상자 기준 0..w×0..h 좌표, 10000자 이하). `fill` 색 또는 null, `stroke` {color,width} 또는 null | C3 "도형·배경(벡터)" — 장식은 path 로 |
| role | 선택 enum: title·subtitle·body·price·required·logo·product·background·deco | F4 템플릿 구성 일치, F5 브랜드 폰트 적용(title→제목 폰트), F7 요약 문구("제목 72→96px") |
| id | 요소 ID 8 hex, 시안 안에서 유일. 생성은 core 함수가 난수 인자를 받아(D4) | F7 패치가 ID 로 가리킴 |
| 저장 안 함 | 줄바꿈 결과·대체 폰트 여부·방향(가로/세로)·경고 배지 | 파생값 — 렌더 엔진·폰트 목록이 바뀌면 다시 계산 |

### F3 그 밖의 저장 파일 — 지금 도입. **되돌리기 어려움(저장 데이터 형식·폴더 배치)**
D5 소유권 그대로, 하위 내용만 정한다.
```
<데이터 폴더>/meta.json                 {formatVersion:1}  폴더 배치 버전(storage)
presets/<id>.json                      프리셋(presets)
presets/assets/<sha256>.<ext>          로고(presets, 참조 없는 파일은 시작 때 정리)
templates/<id>.json                    내 템플릿(templates). 기본 10종은 앱 내장 데이터(`builtin-*` ID)
projects/<id>/project.json             메타·프리셋 복사본·자산 목록(projects)
projects/<id>/design.json              Design(자동 저장 대상, S7 스냅샷 단위)
projects/<id>/chat.json                대화 기록(F7, 항목 추가와 상한 버림만 — 내용은 아래 F7 절)
projects/<id>/undo.json                AI 수정 직전 Design 1개(F7 — 아래 F7 절)
projects/<id>/assets/<sha256>.<ext>    첨부·로고 복사본
fonts/index.json · fonts/<sha256>.<ttf|otf>   업로드 폰트(fonts). 내장 폰트는 앱 내장
```
- **Preset**: `{v,id,name,w,h,grid{cols,rows},outputs["png"|"jpg"|"pdf"|"ai"],dpi,colorSpace:"srgb",fileNamePattern,brand{logos[자산키],colors[],titleFont{family,weight},bodyFont,requiredTexts[],requiredTextPlacement:"bottomMargin"|"besideLogo"},safeMargin{top,bottom,left,right},logoAnchor:"none"|"tl"|"tr"|"bl"|"br"|"bc"}`. 방향은 저장하지 않고 w·h 로 계산.
- **Project**: `{v,id,name,createdAt,updatedAt,presetSourceId,preset(복사본 전체),templateId?,lastProvider?,assets{<키>:{name,mime,w,h}},attachments[키]}`. 원래 파일 이름·픽셀 크기는 여기(F5 텍스트 대체 전달용).
- **Template**: `{v,id,name,design}` — design.canvas 는 기준 크기, 텍스트는 자리표시 문구, 이미지 `src:null`(로고도 자리 + role logo). 템플릿은 자산을 갖지 않는다.
- **불변식**: `design.canvas.w/h == project.preset.w/h`. 프리셋 재적용(F10)만 둘을 함께 바꾼다(core `refit` 순수 함수).
- 시각은 RFC3339 로컬 오프셋 문자열. 프로젝트·프리셋·템플릿 ID = 16 hex(OS 난수, 명령 경계에서 생성).

### F4 자산 참조 — 지금 도입. **되돌리기 어려움**
- 키 = `<SHA-256 소문자 64hex>.<ext>`(ext ∈ png·jpg·svg·ttf·otf, JPEG 는 jpg 로 통일). SVG 는 **정리본** 바이트의 해시. 키는 **그 파일을 가진 컨테이너 폴더의 `assets/` 기준 상대** — 절대 경로를 저장하지 않는다(V5 OS·데이터 폴더 이동).
- 자산 파일은 쓰고 나면 바꾸지 않는다(같은 내용 = 같은 키, 중복 제거). S7 스냅샷은 design.json 만 복사하면 된다.
- 해시 계산·파일 쓰기 = `storage::put_asset(dir, bytes, ext) -> key`(sha2 의존은 storage). core 는 키 형식 검사만(serde 만 유지).
- 폰트는 요소에서 파일이 아니라 `{family, weight}` 로 참조한다. 해석(내장 → 업로드 → 대체 Pretendard)은 render 가 폰트 목록을 받아서 한다(render.md).
- 화면 전달: 백엔드 사용자 URI 스킴 `popasset://<영역>/<키>` (영역 = fonts·builtin-fonts·preset·project/<id>·tmp). 키 정규식 밖은 404 — 임의 경로 없음. 등록 = boot, 해석 = storage. 도입: 단계 2(F3 로고 미리보기). CSP 는 D6 대로 F5 에 켜면서 `img-src`·`font-src` 에 이 스킴 추가.

### F5 AI 응답 경계 — 지금 도입(형식·검증 함수는 단계 4 F5 착수 때 구현, 위치·정책은 지금 확정)
- AI 는 **저장 형식이 아닌 별도 "와이어 형식"**(core `ai_wire`)으로 답한다. 해시·ID·`v` 를 AI 에게 맡기지 않는다.
  - F5 생성: `{"designs":[{"template":"<템플릿 ID>","background":"#…","elements":[…]}]}` — 이미지 요소는 `"attachment":<번호>` 또는 `"logo":<번호>`, ID 는 없어도 됨.
  - F7 수정: `{"ops":[{"op":"set","id":"…","props":{…}},{"op":"add","element":{…},"above":"<id>"?},{"op":"remove","id":"…"}]}`.
- 처리 순서(모두 core 순수 함수, I/O 없음): ① `extract_json(text)` CLI 출력에서 첫 JSON 객체(코드 울타리 허용) ② `parse_wire` serde ③ `from_ai(draft, ctx{preset, attachments, fontCatalog, rng}) -> (Design, Vec<Warning>)` 정규화 ④ F7 은 `apply_ops(design, &WireOps, preset, attachments, id_seed) -> (Design, OpsApplied{applied, skipped, fixes})` + `summarize_diff(before, after)`(단계 5 구현 기준. ~~`apply_ops(design, ops) -> (Design, skipped)`~~ 는 초안 시그니처).
- 검증 정책:

| 상황 | 처리 |
|---|---|
| JSON 없음·필수 필드 타입 틀림·elements 없음 | 형식 오류 → 같은 제공자 1회 재요청 → 다시면 E_BAD_RESPONSE(F6) |
| 모르는 `kind`·첨부 번호 범위 밖 | 그 요소만 버림 + 로그. 남은 요소 0개면 그 시안 실패 |
| 수치 범위 밖(F8 범위) | limits.json 범위로 **고쳐 받음**(clamp) + 로그 (2026-12-04 사용자 승인). 텍스트 `lineHeight` 도 포함(반올림 없음, 없거나 숫자가 아니면 1.25) |
| 색 형식 오류 | 기본색(텍스트 #000000, 도형 #CCCCCC) + 로그 |
| 폰트 목록에 없는 패밀리 | role 에 맞는 브랜드 폰트, 없으면 Pretendard 같은 굵기 → "대체 폰트" 배지 |
| 텍스트 500자 초과 | 500자로 자름 + 로그 |
| F7 없는 ID | 그 op 만 건너뜀 → `일부 변경을 적용하지 못했습니다`(F7) |
| path `d` 에 허용 글자(경로 명령·숫자·`.` `-` `+` `e` `E`·스페이스·탭·줄바꿈·쉼표) 밖의 글자 | 그 요소만 버림. 저장 검증은 거부(메인 결정 2026-12-09, 렌더 주입 방지) |
| 요소 수가 limits 의 `elementsMax` 초과 또는 쓸 요소 0개 | 그 시안만 실패(메인 결정 2026-12-09, 잘라 쓰면 배치가 깨짐) |
| 요구한 수보다 적은 시안 | 일부 성공(F5 `<N>개 중 <M>개`) |
- F7 대화 기록의 `<변경 요약>` 은 AI 가 쓴 문장이 아니라 **실제 적용된 차이**로 core 가 만든다(거짓 요약 방지).
- 재요청 판단(형식 오류 1회) 위치: baseline D4 는 `Provider::run` 안을 가리킨다. `ai` 가 core 를 의존하므로 어느 쪽이든 같은 함수를 부른다 — **AI 경계 결정(단계 3)에서 확정**.
- 측정: 형식 오류마다 로그 한 줄 `[j=<작업ID>] ai_wire: provider=<id> stage=<extract|parse|normalize> reason=<…> bytes=<n>`(응답 원문은 Debug 수준, redact 통과).
- AI 에게 줄 스키마 문서: 지금은 프롬프트 안 예시 + 규칙 문장. 도입 조건: C10 실측에서 CLI 가 JSON 스키마 강제 출력을 지원하면 `schemars` 로 와이어 형식 JSON Schema 를 생성해 넘긴다.

### F6 형식 변경(마이그레이션) 규칙 — 지금 도입
- 모든 저장 JSON 은 `"v"`(정수). 읽기 = `serde_json::Value` 로 `v` 확인 → `v1→v2→…` 변환 체인(core `migrate`) → 타입 역직렬화. 쓰기는 항상 현재 v.
- `v` 를 **올리는** 변경: 필드 이름 변경·삭제·단위·의미 변경, 새 요소 `kind`·새 enum 값(옛 앱이 못 읽음). **올리지 않는** 변경: 기본값이 있는 선택 필드 추가(`#[serde(default)]`).
- 앱이 아는 것보다 큰 `v` → 그 파일만 F10 "열 수 없음"(새 오류 코드 없음, 로그 `newer format v=<n>`). 손상과 같은 격리 경로.
- 옛 v 를 읽어 처음 다시 쓰기 전에 `<파일>.v<옛 v>.bak` 1회 보관(D5 롤백 대비). 옛 형식 읽기 제거는 두 번째 다음 릴리스 이후, 그 v 의 fixture 는 지우지 않는다.
- `meta.json formatVersion` 은 폴더 배치(파일 위치) 변경에만 올린다. 파일 내용 변경은 각 파일 `v` 로.
- path `d` 는 상자 기준 px 좌표 그대로 둔다. 상자를 균일 비율로 바꾸는 refit(F10 재적용)은 d 숫자도 같은 비율로 바꾼다(호 명령의 각·플래그 제외). 편집기(F8) 비균일 크기 변경 때는 d 를 바꾸지 않고 상자(w·h)만 바뀐다 — F7 AI 수정의 `set` w·h 도 같은 규칙(2026-12-09 사용자 확정, 이전: 2026-12-05 "단계 5 착수 때 정한다")
- 다른 형식을 품은 파일(Template 의 design, ProjectMeta 의 preset 복사본): 품은 형식의 `v` 가 올라가면 품는 파일의 `v` 도 올리고 그 변환 단계에서 안의 값을 함께 바꾼다. 안의 `v` 는 따로 읽지 않는다(2026-12-05 메인 결정).

### F7 대화 기록·되돌리기·이미지 설명 — 단계 5. **되돌리기 어려움(저장 데이터 형식)**
상태: 확정(2026-12-09 사용자 승인 — architect 초안, 경계 거부 미기록·변경 0개 그대로·문구 500자·chat 4MiB 반영) · 근거: spec F7·F8(2026-12-09 1·2차 갱신)·F10, 사용자 확정 2026-12-09(되돌리기 파일 보관·실패·취소·적용 안 함도 기록·재적용 때 되돌리기 지움·이미지는 설명 글·path W·H 는 상자만·자르지 않음), 메인 결정 M1~M6(nav-drafts/s5-structure.md §7). 소유 = projects(D5), 타입·순수 규칙 = core, 시계 = projects 명령 경계(D4).

#### F7-1 chat.json
```json
{ "v": 1,
  "entries": [
    { "at": "2026-12-09T22:10:03+09:00", "user": "제목 더 크게, 가격은 빨간색",
      "provider": { "id": "claude", "name": "Claude" },
      "result": "ok", "summary": "제목 72→96px, 가격 색 #E60012" },
    { "at": "2026-12-09T22:14:40+09:00", "user": "배경을 더 밝게",
      "provider": { "id": "codex", "name": "Codex" },
      "result": "failed", "code": "E_TIMEOUT", "message": "Codex 응답이 180초 안에 오지 않았습니다" },
    { "at": "…", "user": "로고 오른쪽으로", "provider": { "id": "claude", "name": "Claude" },
      "result": "failed", "code": "E_CANCELLED", "message": "취소했습니다" },
    { "at": "…", "user": "가격 더 크게", "provider": { "id": "claude", "name": "Claude" },
      "result": "notApplied" } ] }
```
- 항목 1개 = 주고받기 1회(사용자 문장 + 결과) = 화면 2줄. 배열 순서 = 시간 순. 상한은 **줄 단위**(spec F7 가정 "사용자·AI 각 1줄") limits `chatLinesMax`(500, 메인 결정 M4) — 항목마다 2줄이므로 항목은 최대 250개, 넘으면 배열 앞(오래된 것)부터 항목째 버린다(짝이 갈라지지 않음). 버림은 core 순수 함수(`push_entry(entries, entry, max_lines)`)
- `result` 태그 3종: `ok`(+`summary`) · `failed`(+`code`·`message`, 취소도 여기 — `code:"E_CANCELLED"`) · `notApplied`(덮어쓰기 확인 "아니오", 추가 필드 없음). 화면 표시는 사용자 줄 = `user`, AI 줄 = `<provider.name>: <summary>` · `<provider.name>: <code>: <message>` · `<provider.name>: 적용 안 함`(문구는 messages). 합친 표시 문자열은 저장하지 않는다
- `summary` = 화면이 core `summarize_diff` 결과로 만든 문자열(변경 5개 + `외 <n>건`, 0개면 `변경 없음` — M2·M3). `message` = 그때 화면에 보인 F6 표 문구(E_CLI 원문 첫 줄은 이미 키 가림). 둘 다 limits `chatReplyMaxChars`(500 [제안]) 넘으면 잘라 `…`
- 검증(저장 때): `user` trim 1~`editMessageMaxChars`(1000) · `code` = `E_` + 대문자·`_` · `provider.id`·`name` 은 projects 의 기존 짧은 필드 상한 · `at` RFC3339 로컬 오프셋(F3 규칙). 실패 = E_RANGE·E_FORMAT, 그 항목만 안 씀
- **기록하는 것**(2026-12-09 사용자 확정): 성공(`edited`, 변경 0개면 `변경 없음`) · 실패(`failed` 이벤트) · 취소(버튼·편집 화면 이탈 모두, `E_CANCELLED`) · 덮어쓰기 "아니오"(`notApplied`). **안 하는 것**: 작업이 시작되지 않은 경계 거부(빈 문장·E_RANGE·E_FORMAT·E_TOO_MANY·E_NO_PROVIDER·E_PROVIDER_UNUSABLE — 열린 질문 F7-Q2, 권장 = 안 함)
- 편집 화면 이탈 취소는 화면이 사라진 뒤 기록된다 — 화면 작업 훅의 정리 단계가 `jobs_cancel` 과 `projects_record_edit(failed E_CANCELLED)` 를 기다리지 않고 보낸다. 앱 종료로 끊긴 작업은 기록되지 않을 수 있다(허용)
- 파일 읽기 상한 = ~~projects 상수 4MiB [제안](store.rs `MAX_DESIGN_BYTES` 와 같은 자리, limits 아님)~~ 구현에서는 limits `chatFileMaxBytes`(4MiB, 쓰기도 넘으면 E_FILE_SIZE — F7-4 아래 참조). 계산: 항목당 최대 1500자 × 이스케이프 6바이트 + 필드 ≈ 9.3KB × 250 ≈ 2.4MB
- 새 `result` 종류를 더하면 새 enum 값 = `v` 올림(F6)

#### F7-2 undo.json
```json
{ "v": 1, "at": "2026-12-09T22:10:03+09:00", "design": { "v": 1, "canvas": {…}, "elements": [ … ] } }
```
- 내용: 마지막 AI 수정의 **적용 직전** 시안 1개. 덮어쓰기 "예"면 수정 중 직접 편집까지 포함한 시안(M1). 파일이라 편집 화면을 떠나거나 앱을 다시 켜도 남는다(2026-12-09 사용자 확정, T7.2)
- **쓰는 때**: AI 결과 적용(변경 1개 이상) — 이전 것을 덮어쓴다(1단계)
- **그대로 두는 때**: 변경 0개 성공(M3, spec F7 가정)·실패·취소·덮어쓰기 "아니오"(spec F7 사용자 확정)·직접 편집·자동 저장
- **지우는 때**: ① 되돌리기 성공(design.json 쓴 뒤) ② 프리셋 재적용(F10) 성공 뒤 — canvas 크기가 달라 불변식(F3)이 깨지므로(spec F7 2026-12-09 사용자 확정 "재적용 → 되돌리기 지움·버튼 끔", AI 수정 중엔 재적용 버튼 끔) ③ 프로젝트 삭제(폴더째, 기존) ④ 읽기 실패·`design.canvas ≠ project.preset` 은 "없음"으로 보고 다음 AI 적용 때 덮어쓴다(열기는 읽기만 — 열 때 지우지 않음)
- `canUndo` = 파일이 있고 migrate·`validate_design(design, project.preset)` 통과. 화면은 AI 작업 중 되돌리기를 끈다(M6)
- Design 을 품으므로 Design `v` 가 오르면 undo `v` 도 함께 올린다(F6 품은 형식 규칙). 옛 v 의 `.v<n>.bak` 은 **남기지 않는다**(F6 예외 — 일회성 상태, 다음 적용 때 덮어씀)
- 도입 조건: 2단계 S7 전체 히스토리가 들어오면 undo.json 은 스냅샷 1개로 옮기거나 버린다(그때 이 절 갱신)

#### F7-3 이미지 요소 `aiNote`(편집기 칸 이름 `이미지 내용 (AI 참고용)` — 2026-12-17 v030 F29 로 이름 바꿈)
- `ImageProps` 의 선택 필드 `aiNote`(문자열). JSON 에서는 `kind` flatten 때문에 요소 객체 바로 아래에 놓인다: `{ "id":"…", "kind":"image", "role":"product", …, "src":"<키>", "fit":"cover", "aiNote":"빨간 운동화 정면, 흰 배경" }`
- 길이 0~limits `imageNoteMaxChars`(300, 메인 결정) 글자. 글자 = 유니코드 코드 포인트(Rust `chars().count()`, TS `[...s].length` — `textMaxChars` 와 같은 단위, UTF-16 `length` 금지). 화면이 앞뒤 공백을 지우고 비면 필드를 없앤다(`skip_serializing_if`, ts-rs `#[ts(optional)]` → `aiNote?: string`)
- 검증: 넘으면 화면 즉시 E_RANGE + 이전 값(F8), 저장 때 `validate_design` 이 E_RANGE(권위)
- **쓰는 곳**: F7 수정 프롬프트(이미지 요소 줄에 설명, 비었으면 역할·크기만 — 파일·경로·자산 키·원래 파일 이름 없음, T7.7) · 편집기 속성 칸·마우스 올림 툴팁(editor HTML 오버레이)
- **안 쓰는 곳**: render·출력(PNG·JPG·PDF·.ai 의 본문·메타데이터·alt 모두, T8.6) · canvas `DesignView` SVG(`<title>` 금지) · 썸네일 · 로그(길이만)
- **AI 는 못 바꾼다**: F7 `set` 의 `aiNote` 는 모르는 props 와 같이 무시, `add` 로 생긴 이미지·F5 생성(`from_ai`·`brand`)은 필드 없음
- 템플릿 저장(`from_design`)은 지운다(`src` 를 비우는 것과 같은 이유 — 특정 사진 설명). `refit`·`fit_to`·재적용·되돌리기는 보존
- **`v` 를 올리지 않는다**(F6 "기본값이 있는 선택 필드 추가"). Template·undo 도 그대로. 포기하는 것: 이 필드를 모르는 옛 앱이 다시 저장하면 설명이 조용히 사라진다(design.rs 주석 "모르는 필드는 무시, 다시 쓸 때 사라짐"). 배포된 앱이 아직 없어(태그 0개 [실측]) 실제 손실 경로는 없다
- 공유 fixture `design/v1/image-note.json` 추가(기존 v1 fixture 는 그대로)

#### F7-4 쓰기 순서 — projects 프로젝트 lock 안, 파일마다 storage 원자적 쓰기
| 동작 | 순서 | 중간에 끊기거나 쓰기 실패 |
|---|---|---|
| AI 성공(변경 ≥1) | ① undo.json(before) ② design.json(after) ③ chat.json(+항목, 상한 버림) ④ project.json(`lastProvider`·`updatedAt`) | ①·② 실패 = E_SAVE 반환, 화면은 결과를 적용하지 않고 적용 전 시안을 미저장으로 두어 자동 저장 재시도(F10 30초)에 맡김. ①만 되고 끊김 = undo == 화면 시안이라 되돌려도 그대로(무해). ③·④ 실패 = 성공 반환 + WARN(기록 1개·마지막 제공자 누락만) |
| AI 성공(변경 0) | ③ chat.json · ④ project.json(`lastProvider` 만, `updatedAt` 불변) | WARN 만 |
| AI 실패·취소·덮어쓰기 "아니오" | ③ chat.json 만(`lastProvider` 갱신 안 함 — spec "성공 때만") | WARN 만(실패 화면·입력칸 복귀는 이미 됨) |
| 되돌리기 | undo.json 읽기·검증 → design.json → undo.json 지움 → project.json `updatedAt` | design 쓰기 실패 = E_SAVE, 아무것도 안 바뀜. 지움 실패 = WARN, 다시 되돌려도 같은 시안(멱등) |
| 프리셋 재적용 | 기존 순서 뒤 undo.json 지움 | 지움 실패 = WARN, 다음 열기 때 canvas 불일치로 "없음"(F7-2 ④) |
- 화면 줄 세우기: 위 명령은 `useAutosave.run(action)` 안에서 — 진행 중 저장이 끝나길 기다리고 대기 변경은 버린다(before 가 더 새 값). 자동 저장과 엇갈려 옛 시안이 나중에 쓰이는 일을 막는다
- 명령 1개: `projects_record_edit(id, record)`. ~~`{user, provider:{id,name}, result}` 에 `result` = `{ok:{before, after, summary}}` | `{failed:{code, message}}` | `"notApplied"`~~ (초안). **구현(단계 5)**: 요청 record 는 평평한 태그 모양 `{result:"ok"|"failed"|"notApplied", user, provider:{id,name}, before?, after?, summary?, code?, message?}`(ok 는 before·after·summary, failed 는 code·message). provider id 는 `[a-z0-9-]{1,32}`. 시각 `at` 은 명령이 붙인다. 명령 직접 호출도 F7-1 검증을 그대로 받는다(spec F7 무결성)
- `projects_undo(id)` 는 되돌린 Design 을 반환한다(없는 id 는 null, undo.json 이 없거나 깨졌으면 E_FORMAT). `projects_history(id)` 는 `{chat, canUndo}` 또는 null(없는 id). 쓰기 순서는 undo → design → chat → project. 프리셋 재적용은 undo 를 지운다
- 쓰기 상한: design.json·chat.json 쓰기는 limits `designFileMaxBytes`·`chatFileMaxBytes`(각 4MiB)를 넘으면 E_FILE_SIZE
- path 상자: w·h 가 경로보다 작아도 자르지 않는다(spec F8 2026-12-09 사용자 확정) — 저장 형식은 그대로(d 는 상자 기준 좌표, 상자 밖 좌표 허용). 화면 DesignView·출력 모두 clip 을 두지 않는다. 선택 테두리는 상자 기준

#### F7-5 손상·새 형식
| 파일 | 상황 | 처리 |
|---|---|---|
| chat.json | 없음 | 빈 기록(정상, 로그 없음) |
| chat.json | 크기 초과·JSON·타입 오류·`v` 없음 | 빈 기록으로 열기 진행(프로젝트 "열 수 없음" 아님) + WARN. 다음 기록 때 `chat.json.bad` 로 rename(있으면 덮음) 뒤 새 파일 |
| chat.json | 앱보다 큰 `v` | 빈 기록 표시 + WARN `newer format`, **기록 쓰기 건너뜀**(새 앱 데이터 보호) |
| chat.json | 옛 `v` | migrate, 처음 다시 쓸 때 `.v<n>.bak`(F6) |
| undo.json | 없음·손상·큰 `v`·canvas 불일치 | `canUndo=false` + WARN(없음은 로그 없음), 다음 AI 적용 때 덮어씀 |
- 새 오류 코드 없음. 로그: `projects: chat unreadable project=<앞 6자> reason=<…>` · `projects: undo ignored project=<6자> reason=<broken|newer|canvas>` · 기록 쓰기 `projects: edit recorded project=<6자> result=<ok|failed> entries=<n> dropped=<n>`. 문장·설명 원문은 로그에 넣지 않는다(길이만)

#### F7-6 결정과 대안
| 결정 | 채택 | 대안 | 이유 · 포기하는 것 |
|---|---|---|---|
| 기록 단위 | 주고받기 1회 = 항목 1개, 상한은 줄 수(항목 × 2)로 셈 | 줄 하나 = 항목 하나 `{role:"user"|"ai", text}` | spec 가정(줄 단위 500)을 지키면서 버림 때 문장·결과 짝이 갈라지지 않고, 결과 종류를 구조로 둔다. 포기: 2단계에 AI 가 여러 줄로 답하면 항목 모양을 바꿔야 함(v 올림) |
| 취소 표현 | `failed` + `code:"E_CANCELLED"` | 별도 `result:"cancelled"` | spec 표시가 실패와 같은 `<제공자>: <코드>: <문구>` 이고 F6 표에 E_CANCELLED 가 코드로 있다. 종류 1개 적음. 포기: 취소만 거르려면 code 를 봐야 함 |
| 결과 저장 | 표시 문자열(`summary`·`message`) + `code` | 변경 목록(`DesignChange[]`) 저장 후 표시 때 문구 생성 | 구조 저장은 문구가 바뀌면 옛 기록도 다시 그리지만, DesignChange 가 저장 형식이 되어 변경 종류 추가마다 v 를 올려야 한다(되돌리기 어려움 증가). 포기: 문구를 바꿔도 옛 기록은 옛 문구 |
| 제공자 | `{id, name}` 함께 | `id` 만, 표시 때 이름 조회 | 제공자 목록이 바뀌어도(V3) 옛 기록 이름이 남는다. 포기: 이름을 바꿔도 옛 기록은 옛 이름 |
| 쓰기 방식 | 파일 전체 원자적 다시 쓰기 | JSON Lines 덧붙이기 | 원자적 쓰기 규칙(프로젝트 규칙)·상한 버림과 맞음. 포기: 매 기록 수 MB 쓰기 가능 [추정 250항목 1~2MB, F10 2초 안] |
| 상한 위치 | limits `chatLinesMax`·`chatReplyMaxChars`·`imageNoteMaxChars` | 코드 상수 | 명세 수치는 limits 단일 원천(core 규칙). 파일 바이트 상한은 I/O 상한이라 projects 상수(기존 관례) |
| undo 보관 | 파일 | 화면 메모리 | 사용자 확정 2026-12-09(재시작 뒤 유지) |
| 재적용 때 undo | 지움 | before 도 refit 해 보관 | canvas 불변식이 단순. 포기: 재적용 직후 직전 AI 수정 되돌리기 불가 |
| undo `.bak` | 남기지 않음(F6 예외) | F6 대로 `.v<n>.bak` | 일회성 상태라 롤백 가치 없음 |
| 쓰기 순서 | undo → design → chat → project | design 먼저 | undo 먼저면 끊겨도 "되돌리면 그대로"(무해). design 먼저면 끊길 때 옛 undo 가 남아 엉뚱한 시안으로 되돌린다(유해) |
| 실패 기록 경로 | `projects_record_edit` 하나에 `result` 태그 | 명령 2개(`record_edit`·`append_chat`) | 명령 표면 1개, 쓰기 규칙 한 곳 |
| chat 손상 | 빈 기록 + `.bad` | 프로젝트 "열 수 없음" | 기록은 부가 데이터, 시안 열기를 막지 않는다. 포기: 손상 기록은 앱에서 볼 수 없음(`.bad` 1개만 보관) |
| 설명 필드 이름 | `aiNote` | `note`·`alt`·`description` | AI 전용·출력 미포함임이 이름에 드러나고, 나중의 출력 alt 와 섞이지 않는다 |
| 설명 자리 | `ImageProps` | `Element` 공통 | 명세는 이미지만. JSON 위치가 같아(flatten) 나중에 공통으로 옮겨도 형식 불변 |
| 설명 `v` | 안 올림 | v2 로 올림 | F6 규칙. 올리면 모든 시안·템플릿 변환 단계·`.bak` 이 생긴다 |

#### F7-7 열린 질문(메인·사용자 결정 전)
- ~~F7-Q1 취소 기록~~ — 해소: 기록함(2026-12-09 사용자 확정, `failed`+`E_CANCELLED`)
- ~~F7-Q2~~ 해소: 기록 안 함(2026-12-09 사용자 확정) — 작업 전 경계 거부(E_NO_PROVIDER·E_PROVIDER_UNUSABLE·E_TOO_MANY·E_RANGE·E_FORMAT)를 기록할지 — 권장: 안 함(제공자가 실행되지 않음, 화면 메시지만). spec 은 "실패도 기록"만 적어 경계 거부가 포함되는지 불분명
- ~~F7-Q3~~ 해소: 권장대로(2026-12-09 사용자 확정) — 변경 0개 결과 + 수정 중 직접 편집 — 권장: 적용하지 않음(적용하면 직접 편집이 지워짐), 덮어쓰기 확인 없음, 기록 `변경 없음`, undo 그대로
- ~~F7-Q4~~ 해소: 메인 결정 2026-12-09 — `chatReplyMaxChars` 500·chat 파일 4MiB 값 — 권장값 그대로(실측 없음 [추정])

## 근거

- 저장 형식을 Rust 한 곳에서 정의하면 F3·F4·F5·F8·F9·F10 이 같은 정의를 쓰고, 화면 쪽 손 거울이 틀어지는 결함(저장 데이터 형식 = 되돌리기 어려움)을 생성으로 막는다. 타입이 15개 안팎(Design·Element 3종·Shape 4종·Preset·Brand·Template·Project…)이라 손 거울 비용이 F1 때보다 크다.
- 화면 없이 시안을 만드는 경로(F5 카드·S9 CSV 일괄·F9 출력)가 모두 백엔드에 있으므로 정규화·검증이 Rust 에 있어야 한다.
- 겹침 순서를 배열로, 회전 중심을 상자 중심으로 두면 SVG·PDF·CSS 변환 행렬이 같은 식이 된다(render.md).
- 자산을 해시 키로 두면 프로젝트 생성 때 프리셋 로고 복사·S7 스냅샷·한글 파일 이름·경로 길이 문제가 함께 풀린다.
- 와이어 형식을 저장 형식과 나누면 AI 출력 변화(V3 제공자 추가)가 저장 형식 `v` 를 건드리지 않는다.

## 검토한 대안

| 대안 | 얻는 것 | 잃는 것 | 판정 |
|---|---|---|---|
| A. JSON Schema 를 원천으로(`app/shared/schema/`) 두고 Rust(typify)·TS(json-schema-to-typescript) 생성 | 언어 중립, AI 에 스키마를 그대로 넘김 | 생성기 2개, 태그 enum·flatten 표현이 거칠어 Rust 코드가 다루기 나쁨, 도구 실패 지점 증가 | 기각 — AI 스키마는 F5 도입 조건(schemars) |
| B. 손 거울(TS 를 손으로) + 공유 fixture 테스트만 | 의존 0, 가장 단순 | 필드 추가마다 두 곳 수정, fixture 에 없는 필드 불일치는 못 잡음 | 차선 — ts-rs 가 막히면 이것 |
| C. 겹침 순서 `z` 정수 필드 | 순서 변경 때 배열 재배치 불필요 | 중복·빈 번호 정규화 필요, 렌더 전 정렬 | 기각 |
| D. 자산을 원래 파일 이름으로 저장 | 사람이 폴더를 보기 쉬움 | 이름 충돌·한글·경로 길이·복사 중복·스냅샷 공유 불가 | 기각 |
| E. AI 가 저장 형식(Design) 그대로 답 | 변환 단계 없음 | ID·해시·v 를 AI 가 틀림, 제공자 출력 변화가 저장 형식에 새어 듦 | 기각 |
| F. SQLite 한 파일 | 트랜잭션·질의 | 손상 시 전체 영향(F10 격리 요구와 반대), 백업·diff 어려움 | 기각(파일 채택) |

## 결과

- 영향 모듈: `crates/core`(신규, D3 의 Rust `domain`) · `app/src/domain`(신규, 생성 타입) · `storage`(put_asset·popasset 해석) · `presets`·`templates`·`projects`·`fonts`·`jobs`·`export`(core 사용).
- 검사 명령 변경: 워크스페이스 멤버가 생기므로 `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace`(app/CLAUDE.md·src-tauri/CLAUDE.md 갱신은 메인).
- 의존: core 는 serde·serde_json(+dev ts-rs)만. tauri·파일·시계·난수 import 금지(난수·시각은 인자).
- 새 오류 코드 없음. F10 "열 수 없음" 경로에 "새 형식" 사유 추가(로그만).
- 줄 수: core 파일당 350 — design.rs(타입)·validate.rs·ai_wire.rs·migrate.rs·preset.rs·filename.rs 로 처음부터 나눈다.
- F7 절(단계 5, 확정 2026-12-09): core `history.rs`(ChatFile·ChatEntry·UndoFile·`push_entry`)·design.rs `aiNote` · projects(기록·되돌리기 명령) · jobs(수정 프롬프트의 설명 전달) · limits 새 키 5개(`editMessageMaxChars`·`chatLinesMax`·`chatReplyMaxChars`·`imageNoteMaxChars`·`editOpsMax`). 발주 분할은 nav-drafts/s5-structure.md §4.
