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
projects/<id>/chat.json                대화 기록(F7, 추가만)
projects/<id>/undo.json                AI 수정 직전 Design 1개(F7)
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
- 처리 순서(모두 core 순수 함수, I/O 없음): ① `extract_json(text)` CLI 출력에서 첫 JSON 객체(코드 울타리 허용) ② `parse_wire` serde ③ `from_ai(draft, ctx{preset, attachments, fontCatalog, rng}) -> (Design, Vec<Warning>)` 정규화 ④ F7 은 `apply_ops(design, ops) -> (Design, skipped)` + `summarize_diff(before, after)`.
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
- path `d` 는 상자 기준 px 좌표 그대로 둔다. 상자를 균일 비율로 바꾸는 refit(F10 재적용)은 d 숫자도 같은 비율로 바꾼다(호 명령의 각·플래그 제외). 편집기(F8) 비균일 크기 변경 때의 d 처리는 단계 5 착수 때 정한다(2026-12-05 메인 결정)
- 다른 형식을 품은 파일(Template 의 design, ProjectMeta 의 preset 복사본): 품은 형식의 `v` 가 올라가면 품는 파일의 `v` 도 올리고 그 변환 단계에서 안의 값을 함께 바꾼다. 안의 `v` 는 따로 읽지 않는다(2026-12-05 메인 결정).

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
