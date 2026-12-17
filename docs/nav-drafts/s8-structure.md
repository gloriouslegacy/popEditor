# 단계 8 구조안 — v0.2.0 F18·F19·F20·F22 (초안, architect 2026-12-17)

근거: 명세 `docs/spec/v020.md`(F22 는 커밋 043ffed 판) · 모듈 안내(src-tauri·ai·settings·fonts·jobs·assets·projects·render, features generate·editor·settings·settings/chip·presets·canvas) · 코드 확인.
표시: `[실측]` 파일·명령 근거 · `[추정]` · `[제안]` · `[모름]`. 결정마다 **포기하는 것**을 함께 적는다. 되돌리기 어려운 것은 **(되돌리기 어려움)**.
범위 밖: F21(목업 승인 뒤). F19·F22 화면은 지금 화면에 최소로 넣고 모양은 F21 이 바꾼다고 본다.

## 0. 결론 (메인이 읽을 칸)
- **새 모듈 없음(백엔드).** 바뀌는 곳: F18 = ai(model·fetched·새 `agy_split`)·settings dto, F22 = settings(store·명령·DTO)·ai overview·jobs select, F19 = assets(tmp 보관 규칙)·화면 generate, F20 = render(새 `font_scan`·`ttc_face`)·platform(폰트 폴더)·fonts(새 `pc`·`pc_commands`).
- **화면 새 feature 1개 `features/fontPick/`**[제안] — 폰트 고르기 칸이 지금 두 벌이다(presets `FontField`·editor `PropsPanel.FontFields`) [실측]. 묶음 3개·검색·PC 복사를 두 곳에 따로 넣으면 규칙이 갈라진다. 경계 변경이라 사용자 확인 대상(§9 Q5).
- 공개 명령: 추가 `settings_set_default`·`assets_retain_tmp`·`fonts_list_pc`·`fonts_copy_pc` / 삭제 `settings_set_order`·`assets_clear_tmp`. 화면·백엔드가 한 실행 파일로 함께 나가 호환 기간은 필요 없다.
- 저장 형식: `settings.json` 의 `ai.default` 칸 추가·`ai.order` 버림(버전 그대로, 되돌리기 쉬움 — 옛 앱은 `default` 를 모르고 `order` 없으면 기본 순서). `fonts/index.json` 은 **바꾸지 않는다** — TTC 는 복사할 때 그 폰트 하나를 떼어 낸 TTF/OTF 로 저장하는 안을 권한다(§4-3, 명세 "그 파일 그대로 복사·번호 기억"과 달라 Q1).
- F20 실측 [실측]: 이 머신 폰트 368파일·434 face, 헤더만 읽기 88ms(읽은 바이트 20MB/전체 398MB), 통째로 읽기 321ms(둘 다 페이지 캐시가 데워진 상태). krilla 0.8.2 는 TTC 1번 face·가변 폰트(기본 인스턴스)를 서브셋으로 넣고 글자도 뽑힌다. render 는 지금 TTC 를 늘 0번으로 읽는다(font_info·layout·glyph·pdf_text 네 곳).
- 가장 비싼 문제: ① F22 의 `order`·`auto` 를 지우는 일이 시험 파일 20여 개에 걸친다 — `ai::Inputs.order` 칸은 남기고(고정 순서를 넘김) `Board.auto` 만 지워 파급을 줄였다(§2-3) ② 화면 웹뷰가 TTC 의 1번 이후 face 를 FontFace 로 고를 수 없다 [모름 — CSS 에 번호 지정이 없음] → 떼어 내기 안의 근거 ③ 350줄 넘을 파일 7개(§6-1).
- 발주 **51건**(F18 10·F22 20·F19 9·F20 12 — 앞 나누기 A0·R0·P0 3건과 시험·삭제 준비 발주 포함). 순서·병렬은 §7.

## 1. F18 — Claude 기본·agy 바탕/강도 분리·무결성

### 1-1. 파일 (무엇이 바뀔 때 수정되는가)
| 파일 | 바뀌는 것 | 수정되는 때 |
|---|---|---|
| `ai/model.rs` (440줄 중 시험 230 → 먼저 `model_tests.rs` 로) | `LISTED_DEFAULTS` 에 claude `claude-sonnet-5-5`·High, agy 는 바탕 `gemini-4-hydrogen`·Medium. `validate`: claude 모델 null → E_FORMAT(codex 는 지금처럼 null = 기본), agy 는 목록의 바탕·그 바탕의 강도만(목록 없으면 null·null 만). `normalize`: claude null·목록 밖 → Sonnet(강도는 옛 값이 맞으면 유지, 아니면 High), agy 옛 `<바탕>-<강도>`·null → 바탕·그 강도. 강도 목록을 연결 공통 `catalog(id).efforts` 대신 `efforts_of(id, model)`(agy = 바탕별, 그 밖 = 지금 값)로. `args("agy")` = 등록부의 원래 CLI id, 강도는 기존 `lowered` 재사용 | 연결별 모델·강도 규칙 |
| `ai/agy_split.rs` + `_tests` (새, 순수) | `split(&[(id, name)]) -> Vec<Base{base, label, efforts: Vec<(Effort, id)>}>` — 끝 낱말 `low|medium|high|xhigh`(대소문자 무시)·바탕 순서 = 처음 나온 순·표시 이름 끝 ` (Low)` 등 떼기·끝 낱말 없는 id 는 같은 바탕에 끝 낱말 있는 id 가 있으면 뺌·같은 바탕·강도 두 번은 처음 것 | agy CLI id 모양이 바뀔 때 |
| `ai/fetched.rs`(285줄, +~45) | agy 를 저장할 때 `agy_split` 을 돌려 `ids("agy")` = 바탕, `names` = 바탕 표시 이름, `efforts("agy")` = 바탕별 강도(지금 codex 용 칸 재사용), 새 `cli_id(conn, base, effort) -> Option<&'static str>`. `models-cache.json` 은 CLI id 그대로(불변 — 읽을 때 다시 나눔) | 등록부 저장 모양 |
| `ai/agy.rs` | `model_args` 가 원래 id 를 받음(모델 = 바탕이 아님) | agy 인자 |
| `settings/dto.rs` | `ChoiceDto.effortsByModel`(agy 만 채움, 다른 연결 빈 맵 → 화면은 `efforts`) | 화면 DTO |
| `jobs` | 코드 변경 없음 — 요청 경계가 이미 `model::validate` 를 씀 [실측 jobs CLAUDE.md "choice 검사"]. T18.6 요청 쪽 시험만 | — |
| 화면 `ipc/settings.ts` · 새 `features/settings/modelRules.ts`(+test) · `ModelPick.tsx` · `chip/ConnPopover.tsx` | `effortsFor(choice, model)`·`fitEffort(levels, e)`(낮춤 규칙 = 백엔드 `lowered` 와 같은 규칙, 시험 표 공유 [제안]). 설정 카드 모델 바꿈 → 맞춘 강도를 함께 `setModel`. 칩 강도 버튼 = 그 모델 강도, `기본` = 맞춘 값. Claude `CLI 기본값` 은 `cliDefault=false` 로 자동으로 사라짐 | 고르기 화면 규칙 |

포기하는 것: 낮춤 규칙이 Rust·TS 두 곳에 있다(설정 저장이 (Carbon, xhigh)를 E_FORMAT 으로 받아야 해서 화면이 먼저 맞춰야 함 — 명세 예시). 대신 같은 표로 두 쪽 시험을 맞춘다.

## 2. F22 — 기본 AI (자동 없앰)

### 2-1. 백엔드 파일
| 파일 | 바뀌는 것 |
|---|---|
| `settings/mod.rs` · `store.rs` | `Prefs.default_ai: Option<String>`(연결 7종 밖이면 읽을 때 None + WARN 한 줄, 값 없음), `set_default(id: Option<&str>)`(7종·null 밖 E_FORMAT field `provider`). 쓰기에 `ai.default`, 읽기는 `order` 를 버림. `Prefs.order`·`set_order`·`MAX_ORDER_LEN` 삭제 |
| `settings/migrate.rs` | v1 → v2 에서 order 를 더 만들지 않음(v0.1.x 에서 올라오면 기본 AI 없음 — 명세) |
| `settings/conn_commands.rs` | 새 명령 `settings_set_default(provider: string|null)`(set_enabled 옆), `check_order` 삭제, `board_dto` 가 고정 순서를 넘김 |
| `settings/commands.rs` · `handlers.rs` | `settings_set_order` 삭제·`settings_set_default` 등록, `build` 가 `default` 를 채움 |
| `settings/dto.rs` | `AiOverview.default: ConnId|null` 추가, `order`·`auto`·`ConnRowDto.auto` 삭제. `connBadge.state` 뜻을 바꿈(아래) |
| `settings/usage_commands.rs` · `jobs/lifecycle.rs` · `jobs/real_cli_bench.rs` | `Inputs.order` 에 `&prefs.order` 대신 고정 순서 |
| `ai/conn.rs` | `sub_order() -> &'static [String]`(표의 구독 순서 claude→codex→agy, LazyLock) — 고정 순서 단일 원천 |
| `ai/overview.rs` | `Board.auto`·`lead`·`SubState::auto` 삭제. `badge()` 새 규칙: `checking` = 첫 상태 확인 전(rows None), `none` = 직접 쓸 수 있는 연결 0(구독 direct·키 Readable 하나도 없음), `conn` = 그 밖. `retry_target` 은 그대로(구독 순서가 고정이라 F6·D3 재시도 = 고정 순서) |
| `jobs/select.rs` | `AUTO` 와 자동 분기 삭제. `"auto"`·빈 값·표 밖 id → 지금의 `(None, None)` 경로로 E_NO_PROVIDER(명세 "직접 호출 경계는 E_NO_PROVIDER"). `runnable()` 은 재시도용으로 남김 |

공개 명령 이름 후보: **`settings_set_default`**(권장 — `settings_set_model`·`settings_set_enabled` 와 같은 꼴, 인자 이름 `provider` 는 jobs 요청과 같은 말) / `settings_set_default_ai`(뜻이 더 분명, 이름 규칙 `<모듈>_<동사>` 에서 길어짐). `settings_set_order` 는 삭제(남기면 죽은 명령).

### 2-2. 화면 파일
| 파일 | 바뀌는 것 |
|---|---|
| `chip/connChoice.ts` | `ConnPick` 에서 `"auto"` 삭제, `autoTarget` 삭제, `defaultPick(ov, place, last)`: 생성 = 기본 AI, 편집기 = `last` 가 direct 면 last 아니면 기본 AI, 기본 AI 없음 → `"NO_DEFAULT"` |
| `chip/providerError.ts` | `auto` 인자 삭제. provider null = 기본 AI 없음(버튼 끔 + 안내 — 오류 줄 아님) |
| `chip/ConnChip.tsx` · `ConnPopover.tsx` | 칩 `기본 AI 없음`·못 쓰는 연결은 이름 + 상태 글자, 팝업 `자동` 줄 삭제 |
| `settings/index.ts` | `autoTarget` 재수출 삭제 |
| `generate/GenerateForm.tsx` · `generateDraft.ts` · `JobArea.tsx` | `AUTO`·`?? "auto"` 삭제, 기본 AI 없음 → `시안 만들기` 끔 + `설정에서 기본 AI 를 고르세요` + `설정 열기` |
| `editor/ChatPane.tsx` | 처음 값 = 마지막 사용 연결 → 기본 AI, `autoTarget` 삭제, 기본 AI 없음 → 보내기 끔 + 안내 |
| 새 `settings/DefaultAiPick.tsx` · `AiSection.tsx` · `aiStore.ts` | 설정 AI 맨 위 칸(쓸 수 있는 연결 + 지금 값(못 쓰면 상태 글자), API 키면 `사용한 만큼 요금이 나갑니다.`, OpenRouter 면 `무료 모델은 느리거나 하루 한도가 있습니다.`), `setDefault`, `move` 삭제 |
| `settings/SubCard.tsx` · `ipc/settings.ts` | 순서 ↑↓·`setOrder` 삭제, `AiOverview.default` 타입 |
| `settings/ConnBadge.tsx` | 배지: `checking` → `AI: 확인 중` / 기본 AI 있음 → `기본 AI: <이름>`(못 쓰면 이름 옆 상태 점 색·title 상태 글자) / 없음 → `기본 AI 없음`(설정 AI 절) / 연결 0 → `AI 연결 안 됨`. 겹칠 때 앞선 쪽은 Q2 |

### 2-3. `order` 를 다 지우지 않는 이유 [제안]
`ai::Inputs.order` 는 이름은 우선순위지만 시험 13곳이 "보드에 넣을 구독 목록"으로 쓴다(`order: &[]` = 구독 없음 등) [실측 grep]. 칸을 지우면 시험 뜻을 모두 다시 써야 한다. 칸은 두고 호출부 4곳이 `conn::sub_order()` 를 넘긴다. 포기하는 것: 칸 이름이 지금 뜻("순서 고정 구독 목록")과 조금 어긋남 — 칸 주석만 고친다.

### 2-4. 대체되는 시험 → 발주 (명세 F22 끝 목록)
| 옛 시험 | 있는 곳 [실측 grep] | 다시 쓰는 발주 |
|---|---|---|
| T5.7 | jobs/select_tests.rs · generate/provider.test.tsx | D5(경계 E_NO_PROVIDER) · DF3(버튼 끔·안내) |
| T6.4 | jobs/select_tests.rs | D3(고정 순서 재시도) |
| T7.9 | editor chip·chat.test · chip/connChoice.test·ConnPopover.test · jobs/commands_edit_tests.rs | DF1·DF4 (commands_edit 의 auto 거부 시험은 D4 에서 표 밖 id 로) |
| T12.1 | jobs/select.rs·select_tests.rs·conn_e2e_tests.rs | D4·D5 |
| T12.20~T12.23 | editor chip.test · settings/store_tests.rs(T12.23) | DF1·DF4·D8a |
| T12.25 | settings/conn_tests.rs·model_cache_tests·store_tests | D6b-1·D8a(해당 줄만) |
| T12.26(우선순위 부분) | settings/conn_tests.rs | D7 |
| T12.27 | shell/AppFrame.test.tsx(481줄) | DF7(새 `ConnBadge.test.tsx` 로 옮김) |

## 3. F19 — 시안 목록 수명·임시 첨부 복사·같은 시안 다시 열기

### 3-1. 사실 [실측]
- `projects_create` 는 이미 tmp 첨부를 **복사**한다(`storage::tmp::copy_asset`, projects/create.rs). 두 번째 프로젝트에 첨부가 없어지는 원인은 화면이 생성 화면을 떠날 때 `Attachments` 언마운트가 `assets_clear_tmp` 로 tmp 를 통째로 지우는 것이다.
- 결과 목록은 `useGenerateJob` 의 컴포넌트 상태라 탭을 오가면 사라진다. 프리셋은 `done` 이벤트의 `preset`(생성 때 값)을 이미 쓴다 → "생성 때 프리셋" 은 그대로 맞음.
- 인쇄 그림(export)도 tmp 에 있으나 `TmpAssets` 메타 맵에는 없다 → 키 단위로 맵 항목만 지우면 인쇄 그림은 건드리지 않는다.

### 3-2. 파일
| 파일 | 바뀌는 것 |
|---|---|
| `assets/mod.rs`(346줄 → 먼저 명령을 새 `assets/commands.rs` 로) | `TmpAssets::retain(keep)`: 맵에서 keep 밖 키와 그 파일을 지움, 메타는 먼저 비움(지금 `clear` 와 같은 순서) |
| `assets/commands.rs` | `assets_clear_tmp` → **`assets_retain_tmp(keep: string[])`**(개수 ≤ tmp 안전 상한 50·키 형식 밖 E_FORMAT) |
| `storage/tmp.rs` | `remove_tmp_asset(data_dir, key)` — 일반 파일만(링크면 링크 자체만), 없으면 성공 |
| `handlers.rs` | 등록 이름 바꿈 |
| 새 `generate/resultStore.ts`(+test) | 앱 전체 목록 하나(메모리): `{result, sent, picked, opened: Map<번호, projectId>}`. `replace` 는 `done` 이고 1안 이상일 때만, 바꿀 때 `assets.retainTmp(새 sent 키)` |
| `generate/useGenerateJob.ts` · `JobArea.tsx` | done → `resultStore.replace`. 생성 중·실패·취소에도 앞 목록을 보이고 고르기·편집은 끔 |
| `generate/ResultGallery.tsx` · `VariantCard.tsx` | 누르기 = 선택(한 번에 하나, Enter·Space), `이 시안으로 편집` 버튼·더블클릭 = 편집. 같은 번호에 `opened` 가 있으면 `projects.open(id)` → null(지움)이면 새로 만듦 |
| `generate/Attachments.tsx` · `ipc/assets.ts` | 언마운트·도중 떠남 → `retainTmp(목록이 쓰는 키)`(보내지 않은 첨부만 지움) |

공개 명령 후보: **`assets_retain_tmp(keep)`로 바꿈**(권장 — 지우는 경로가 하나, 부르는 곳도 Attachments 하나 [실측]) / `assets_clear_tmp` 를 두고 `assets_retain_tmp` 추가(죽은 명령이 남음). 프로젝트 존재 확인은 새 명령 없이 `projects_open`(없음 → null) [제안] — 포기하는 것: 열 때 한 번 더 읽음(편집기도 연다). 대안 `projects_list` 는 모든 project.json 을 읽어 더 비쌈.

## 4. F20 — PC 폰트 (사전 실측과 `[미정]` 권장안)

### 4-1. render 실측 [실측 코드]
- **TTC**: `font_info`(`Face::parse(bytes, 0)`, 주석 "컬렉션이면 첫 face")·`layout`(`rustybuzz::Face::from_slice(data, 0)`)·`glyph`(`Face::parse(font, 0)`)·`pdf_text`(`Face::parse(f.bytes, 0)`·`krilla::Font::new(.., 0)`) 네 곳이 0번 고정. `FontKey`·`PdfFont` 에 번호 칸이 없다. 화면 `canvas/fontFaces.ts` 는 `new FontFace(family, url(...))` — CSS 에 모음 안 번호를 고르는 방법이 없어 0번 밖 face 를 웹뷰가 그리지 못한다 [모름 — WebView2·WebKitGTK 의 TTC 처리 자체도 미확인].
- **부분 넣기**: PDF 는 krilla 가 늘 서브셋으로 넣는다. fsType 제한(0x0002)·서브셋 금지(0x0100)·비트맵 전용(0x0200)은 이미 `Embedding::Outline` → 윤곽선으로 그림(`outlined` 보고) [실측 font_info.rs·pdf_text.rs]. .ai 는 PDF 와 같은 경로 [추정 — export 안내 "PDF·.ai"]. 그래서 출력은 "부분 넣기를 쓴다" → 명세대로 bit 8 도 목록에서 뺀다.
- **가변 폰트**: render 는 변형 좌표를 넣지 않는다 → 셰이핑·윤곽·PDF 모두 기본 인스턴스. krilla 서브셋은 `subsetter::subset_with_variations(.., &[])` 경로(Cargo.lock 의 subsetter 가 skrifa·write-fonts 를 끌어옴 = variable-fonts 기능 켜짐).
- **스크래치 실측**(앱과 같은 판 krilla 0.8.2·ttf-parser 0.25.1·rustybuzz 0.20.1, 앱 코드 아님): `NotoSansCJK-Regular.ttc` 1번 face → PDF 성공, `pdffonts` = `NotoSansCJKkr-Regular` CID Type 0C emb·sub·uni yes, `pdftotext` = 넣은 한글 그대로. `Ubuntu[wdth,wght].ttf`(가변) → `Ubuntu-Regular` CID TrueType emb·sub·uni yes, 글자 그대로. 결론: krilla 는 TTC 번호·가변 기본 인스턴스 모두 출력 가능.

### 4-2. 폴더·개수·시간 실측 [실측 이 머신, Linux]
- fontconfig 2.17.1, `/etc/fonts/fonts.conf` 의 dir: `/usr/share/fonts`·`/usr/local/share/fonts`·`xdg:fonts`(= `~/.local/share/fonts`)·`~/.fonts`. conf.d 에 추가 dir 없음.
- 폰트 파일 368(ttf 305·otf 35·ttc 14, 그 밖 확장자 575 — pcf.gz·t1·afm 등은 대상 아님), face 434, 30MB 넘는 파일 0(가장 큰 TTC 27.4MB), 링크 22(14개 = ubuntu 폰트가 같은 폴더의 가변 파일을 가리킴, 8개 = `cmap/` 이 폴더 밖 poppler 를 가리킴), 한글 음절 두 글자 지원 face 81, 가변 face 22, fsType 제한·서브셋 금지 0, 패밀리 231·(패밀리, 굵기) 380.
- 시간(페이지 캐시 데운 상태, release 빌드): 폴더 훑기 3ms, **헤더만 읽기 88ms**(테이블 목록 + name·OS/2 앞 128B·cmap·fvar 유무, 읽은 바이트 20.4MB = 전체 398MB 의 5%), 통째로 읽고 파싱 321ms. 차가운 디스크 시간은 못 잼(캐시 비우기에 root 필요) [모름] — 바이트 비율로 헤더 방식이 통째 방식보다 열 배 이상 덜 읽는다 [추정].
- Windows [추정, 미실측]: 시스템 `%WINDIR%\Fonts`(보통 수백~1천여 파일, `malgun.ttf`·`batang.ttc`·`msgothic.ttc` 같은 TTC 포함)·사용자 `%LOCALAPPDATA%\Microsoft\Windows\Fonts`(사용자만 설치한 폰트). 디자인 작업 PC 는 수천 개 [추정].

### 4-3. 권장안 (`[미정]` 항목)
| 항목 | 권장 [제안] | 포기하는 것 |
|---|---|---|
| 읽을 폴더 | Linux 고정 4곳(위 fontconfig 기본 dir, `XDG_DATA_HOME` 있으면 그 `fonts`). Windows 2곳(`FOLDERID_Fonts`·`LocalAppData\Microsoft\Windows\Fonts`, `platform` 의 알려진 폴더 — windows-sys `Win32_UI_Shell` 이미 켬 [실측 Cargo.toml]). OS 분기는 `platform::font_dirs()` 한 함수 | fontconfig conf.d 가 더한 폴더·Windows 레지스트리에만 있는 사용자 폰트는 안 보임(XML 파싱·`fc-list` 실행·libfontconfig 링크를 피함) |
| 링크 | 링크는 따라가되 실제 경로(canonicalize)가 읽는 폴더 중 하나 안일 때만. 같은 실제 경로는 한 번만(ubuntu 링크 14개 중복 제거). 폴더 깊이 8 | 폴더 밖을 가리키는 폰트 링크는 안 보임(명세 무결성 그대로) |
| 개수 상한 | `limits.json` 새 키 `pcFontFilesMax` 10000 · `ttcFacesMax` 64 · `pcFontDirDepthMax` 8. 30MB 는 지금 `fonts/check.rs` 상수 `MAX_UPLOAD_BYTES` — 이번에 `fontFileMaxBytes` 로 limits.json 에 옮김[제안] | 1만 파일 넘는 PC 는 뒤쪽이 안 보임(로그 개수만) |
| 읽는 시점·캐시 | 폰트 칸을 처음 열 때 `fonts_list_pc` 가 `spawn_blocking` 으로 한 번 훑고 세션 메모리에 둠(single-flight). 앱 시작 때 읽지 않음·디스크 캐시 없음. 내 폰트·내장과 겹침 제외는 응답 때마다 계산(복사 직후 PC 묶음에서 바로 빠짐) | 앱을 켠 채 새로 설치한 폰트는 다시 켜야 보임 |
| 헤더 읽기 | 앱 `fonts/pc.rs` 가 파일을 열고 범위 읽기 함수를 render 의 순수 `font_scan::scan_faces(len, read_range)` 에 넘김(render 는 fs 없음 규칙 유지). 패밀리 규칙은 `font_info` 와 같은 함수 공유(F11 — 영어(미국) 이름 먼저, 그래서 `맑은 고딕` 은 `Malgun Gothic` 으로 보일 것 [추정]) | render 에 범위 읽기 콜백 API 하나가 생김 |
| TTC | 목록은 face 마다 한 줄. **복사할 때 그 face 하나를 떼어 낸 독립 TTF/OTF 로 저장**(render 순수 `ttc_face(bytes, index)`) → 그 뒤는 업로드 폰트 경로(check·put_asset·index.json) 그대로, render·화면·index.json 은 0번만 앎 | 명세 "그 파일 그대로 복사·번호 기억"과 다름(Q1). CJK TTC 는 공유 테이블을 그대로 담아 떼어 낸 파일도 큼(≤ 원본) |
| 가변 폰트 | 파일 하나 = 한 줄, 기본 인스턴스·OS/2 굵기로 목록에 넣음(출력 실측 통과). 이름 붙은 인스턴스(Light·Bold…)는 따로 안 보임 | 가변 폰트의 다른 굵기를 못 고름(render 전반에 변형 좌표가 필요 — 이번 범위 밖) |
| 기울임 face | 목록에서 뺌[제안, 메인 결정 후보] — 앱의 폰트 참조가 패밀리+굵기뿐이라 같은 굵기의 보통 face 와 부딪힘 | 기울임 전용 패밀리는 안 보임 |
| 부분 넣기·라이선스 | fsType bit 1·9 빼고, 출력이 늘 서브셋이라 bit 8 도 뺌(명세). 읽을 수 없는 fsType 도 뺌(render 가 윤곽선으로 보는 것과 같은 쪽) | — |
| 이름 미리보기 보안 | **v0.2.0 은 PC 폰트를 그 모양으로 미리 보이지 않음**(이름은 앱 글꼴). 복사된 `내 폰트` 는 지금처럼 `popasset://fonts/<키>` 로 미리 보임. OS 폰트 파일을 화면에 내주려면 popasset 새 영역(목록 id → OS 경로)이 필요하고 웹뷰 폰트 파서에 사용자 폴더의 아무 파일이나 먹이게 됨 | 고르기 전에 모양을 못 봄(F21 목업에서 사용자 확인 — Q3) |
| 경로·로그 | 화면에는 id(실제 경로 + face 번호의 sha256 앞 16hex)만. 로그는 개수·건너뛴 이유별 개수만(경로·이름 없음) | — |

### 4-4. 파일
| 파일 | 수정되는 때 |
|---|---|
| render 새 `font_scan.rs`(+tests) | face 요약(패밀리·굵기·기울임·fsType·한글 음절·가변) 읽기 규칙 |
| render 새 `ttc_face.rs`(+tests) · `lib.rs` | 모음에서 face 떼어 내기(Q1 이 권장안일 때만) |
| `platform/mod.rs`·`linux.rs`·`other.rs`·`windows.rs` | OS 폰트 폴더 목록 |
| 새 `fonts/pc.rs`(+`pc_tests.rs`) | PC 목록 훑기·거르기·정렬·세션 캐시 |
| 새 `fonts/pc_commands.rs`(+tests) · `fonts/mod.rs`(320줄 — 선언·재수출만) · `handlers.rs` | `fonts_list_pc`·`fonts_copy_pc(id)`: 목록 밖·빈 id E_FORMAT, 30MB E_FILE_SIZE, 손상 E_FILE_BROKEN, 같은 패밀리·굵기가 이미 있으면 복사 없이 성공. 복사 직전 경로를 다시 검사(폴더 안·링크 밖 아님·크기) |
| `fonts/store.rs`(492줄 → 먼저 시험 분리) | 업로드 경로를 복사도 쓰게 "충돌이면 성공" 분기 하나 |
| `shared/limits.json` · `crates/core/src/limits.rs`(362줄 [실측] — 넘으면 시험 분리) · `src/domain/limits.ts` | 새 상한 |
| 화면 `ipc/fonts.ts` · 새 `features/fontPick/`(FontPicker·usePcFonts·index) · `presets/FontField.tsx`·`BrandKit.tsx`·`PresetForm.tsx` · `editor/PropsPanel.tsx` | 묶음(내장 → 내 폰트 → PC)·검색·라이선스 줄 / 복사 시점: 편집기 = 요소에 적용할 때, 브랜드 킷 = 저장할 때(명세) |

공개 명령 후보: **`fonts_list_pc`·`fonts_copy_pc(id)` 따로**(권장 — 내장·내 폰트 목록(`fonts_list`)은 지금처럼 바로 오고 PC 훑기 시간이 그 응답을 막지 않음, `fonts_layout`·export 는 그대로) / `fonts_list` 에 `source: "pc"` 를 섞기(명령 수 하나 덜, 대신 편집기를 열 때마다 첫 훑기를 기다림).

## 5. 공개 계약·데이터 요약
| 바뀌는 것 | 호환 | 되돌리기 |
|---|---|---|
| `settings.json` `ai.default` 추가·`ai.order` 버림(formatVersion 2 그대로) | 옛 앱이 새 파일을 읽으면 order 없음 → 기본 순서·`default` 무시, 저장하면 `default` 사라짐(받아들임 — settings 규칙 "칸 추가는 버전 그대로") | 쉬움 |
| IPC 명령 4개 추가·2개 삭제, `AiOverview` 칸(default 추가, order·auto·conns[].auto 삭제, effortsByModel 추가) | 화면·백엔드가 한 실행 파일 — 호환 기간 없음 | 쉬움 |
| `fonts/index.json` | 권장안이면 안 바뀜. Q1 에서 "번호 기억"을 고르면 칸 `index` 추가 **(되돌리기 어려움 — 저장 형식, ADR 새 절 먼저)** | — |
| `models-cache.json` | 안 바뀜(CLI id 그대로) | — |

## 6. 대안 설계 (트레이드오프)
- **F22 대안 B — 백엔드가 기본 AI 를 고름**: 요청 `provider` 를 비우면 jobs 가 `Prefs.default_ai` 로 정함. 얻는 것: 기본 AI 판정이 백엔드 한 곳. 포기: 칩이 처음부터 구체 연결을 보여야 하므로 화면도 기본 AI 를 알아야 해 판정이 결국 두 곳, "비운 provider" 라는 새 뜻이 생김. → 권장 A(화면이 늘 구체 id, 백엔드는 auto 삭제).
- **F20 대안 — TTC 통째 복사 + 번호 기억**(명세 문구): 얻는 것: 명세 그대로, 복사 바이트가 원본과 같음. 포기: render 네 곳·`FontKey`·`PdfFont`·`fonts_layout` 입력·`index.json` 형식(되돌리기 어려움)에 번호 칸, 화면 FontFace 가 0번 밖 face 를 못 고르는 문제를 따로 풀어야 함(화면과 출력 모양이 달라짐). → 권장: 떼어 내기(Q1).
- **F19 대안 — 생성 화면을 숨긴 채 마운트 유지**: shell 이 생성 화면을 언마운트하지 않으면 목록·첨부가 저절로 남음. 포기: shell 화면 전환 규칙(F1) 변경, 숨은 화면의 진행 중 작업·window paste 리스너가 계속 살아 있음. → 권장: 모듈 메모리 `resultStore`(aiStore 와 같은 꼴).
- **F18 대안 — agy 나누기를 화면에서만**: DTO 는 CLI id 그대로 주고 화면이 묶음. 포기: 저장·요청 경계(바탕·강도 검사)가 백엔드에 있어 결국 백엔드도 나눠야 함 → 두 벌. → 권장: ai 등록부에서 한 번.

### 6-1. 350줄 넘을 파일 (사전 분할)
| 파일 | 지금 [실측] | 조치 |
|---|---|---|
| `ai/model.rs` | 440(운영 210·시험 230) | A0 — 시험을 `model_tests.rs` 로 |
| `ai/fetched.rs` | 285 | +~45 예상 [추정] — 넘으면 agy 저장을 `fetched_agy.rs` 로 |
| `assets/mod.rs` | 346 | R0 — 명령을 `assets/commands.rs` 로 |
| `fonts/store.rs` | 492(인라인 시험) | P0 — 시험을 `store_tests.rs` 로 |
| `fonts/mod.rs` | 320 | 새 명령은 `pc_commands.rs`, mod.rs 는 선언·재수출만 |
| `crates/core/src/limits.rs` | 362 | P4 전에 운영 줄 확인, 넘으면 시험 분리 |
| `shell/AppFrame.test.tsx` · `settings/store_tests.rs` · `commands_tests.rs` | 481 · 466 · 459 | 새 시험은 새 파일(`ConnBadge.test.tsx`·`store_default_tests.rs`) |

## 7. 구현 발주 분할표
열: 이름 · Files(수정·새) · T · 앞 발주. 같은 파일을 쓰는 발주는 순차. `med` = 기계적 발주(effort medium).

### F18
| 이름 | Files | T | 앞 |
|---|---|---|---|
| A0 med | ai/model.rs · 새 ai/model_tests.rs | 기존 시험 통과(T2.9) | — |
| A1 | ai/model.rs · ai/model_tests.rs · settings/model_tests.rs | T18.1(백엔드) | A0 |
| A2 | 새 ai/agy_split.rs · 새 ai/agy_split_tests.rs · ai/mod.rs | T18.2(나누기 규칙) | — (A0 와 병렬) |
| A3 | ai/fetched.rs · ai/fetched_tests.rs · ai/model.rs · ai/model_tests.rs · ai/agy.rs | T18.3(인자 = 원래 id·낮춤) | A1·A2 |
| A4 | ai/model.rs · ai/model_tests.rs · settings/model_cache_tests.rs | T18.4(옛 값·빈 목록) | A3 |
| A5 | settings/dto.rs · settings/model_tests.rs | T18.2(DTO effortsByModel·표시 이름) | A3 |
| A6 | settings/model_tests.rs · jobs/generate_model_tests.rs · (edit 쪽 시험 파일 1개) | T18.6(저장·요청 경계) | A4·A5 |
| A7 | ipc/settings.ts · 새 settings/modelRules.ts · 새 modelRules.test.ts · settings/ModelPick.tsx · settings/AiSection.test.tsx | T18.3(화면 — 모델 바꾸면 맞춘 강도 저장) | A5 |
| A8 | chip/ConnPopover.tsx · chip/ConnPopover.test.tsx · ipc/overview.testkit | T18.5 | A7 |
| A9 | settings/AiSection.test.tsx · ipc/overview.testkit | T18.1(화면 — CLI 기본값 없음) | A8 |

### F22 (백엔드 → 화면 → 백엔드 삭제 순)
| 이름 | Files | T | 앞 |
|---|---|---|---|
| D1 | settings/mod.rs · settings/store.rs · 새 settings/store_default_tests.rs | T22.5(저장 경계 E_FORMAT·왕복) | — |
| D2 | settings/conn_commands.rs · settings/dto.rs · settings/commands.rs · handlers.rs · settings/conn_tests.rs | T22.1(백엔드 저장·재시작 유지) | D1·A5(dto.rs) |
| D3 | ai/conn.rs · jobs/lifecycle.rs · jobs/real_cli_bench.rs · settings/usage_commands.rs · settings/conn_commands.rs | T6.4 대체(재시도 = 고정 순서) | D2 |
| DF0 | shared/messages.ko.json · shared/messages.en.json | T14.1(F22·F19·F20 새 문구 키를 한 번에 — 쓰는 곳이 없는 키를 막는 시험이 있으면 [모름] 첫 사용 발주로 합침) | — |
| DF1 | chip/connChoice.ts · connChoice.test.ts · chip/providerError.ts · providerError.test.ts · ipc/settings.ts(+overview.testkit) | T22.1(칩 처음 값 규칙) | D2·A8 |
| DF2 | chip/ConnChip.tsx · chip/ConnPopover.tsx · chip/ConnPopover.test.tsx · settings/index.ts | T22.2(자동 줄 없음) | DF1·DF0 |
| DF3 | generate/GenerateForm.tsx · generate/generateDraft.ts · generate/JobArea.tsx · generate/provider.test.tsx · ipc/jobs.ts | T22.3(안 골랐을 때 버튼 끔·안내, 칩 직접 고르면 실행) | DF2 |
| DF4 | editor/ChatPane.tsx · editor/chip.test.tsx · editor/chat.test.tsx | T22.1(편집기 처음 값 = 마지막 사용 → 기본 AI) | DF2 |
| DF5 | 새 settings/DefaultAiPick.tsx · settings/AiSection.tsx · settings/aiStore.ts · settings/AiSection.test.tsx | T22.1(설정 칸·요금 안내 줄) | DF1·A9 |
| DF6 | settings/SubCard.tsx · settings/SubCard.test.tsx · settings/aiStore.ts · ipc/settings.ts | T22.2(순서 ↑↓ 없음) | DF5 |
| DF8 | generate/provider.test.tsx · editor/chip.test.tsx | T22.4(못 쓰는 기본 AI 바꾸지 않고 알림) | DF3·DF4 |
| D4 med | jobs/generate_tests.rs · jobs/generate_model_tests.rs · jobs/commands_tests.rs · jobs/skills_generate_tests.rs · jobs/conn_e2e_tests.rs | 준비(시험의 `"auto"` → 구체 id, 동작 변화 0) | A6 |
| D5 | jobs/select.rs · jobs/select_tests.rs · jobs/generate.rs · jobs/real_cli_bench.rs · jobs/commands_edit_tests.rs | T22.3(경계 — `"auto"`·빈 값 E_NO_PROVIDER), T5.7·T12.1 대체 | D4·D3·DF3 |
| D6a | ai/overview.rs · ai/overview_tests.rs · settings/conn_commands.rs · settings/conn_tests.rs · settings/commands_tests.rs | T22.6(백엔드 배지 state 새 뜻) | D3 |
| DF7 | settings/ConnBadge.tsx · 새 settings/ConnBadge.test.tsx · shell/AppFrame.test.tsx | T22.6(화면 배지), T12.27 대체 | D6a·DF1 |
| D6b-1 | settings/dto.rs · settings/conn_commands.rs · settings/conn_tests.rs · settings/commands_tests.rs | 준비(DTO `auto`·`conns[].auto` 삭제), T12.25 해당 줄 | DF2~DF7 |
| D6b-2 | ai/overview.rs · ai/overview_tests.rs · jobs/select.rs · jobs/select_tests.rs | 준비(`Board.auto`·`lead` 삭제) | D6b-1·D5 |
| D7 | settings/commands.rs · settings/conn_commands.rs · handlers.rs · settings/conn_tests.rs · settings/commands_tests.rs | T22.2(백엔드 `settings_set_order` 없음), T12.26 우선순위 부분 대체 | DF6·D6b-1 |
| D8a | settings/store.rs · settings/migrate.rs · settings/store_tests.rs | T22.5(옛 order 버림·다음 저장 때 사라짐), T12.23 대체 | D7 |
| D8b | settings/mod.rs · settings/dto.rs · settings/commands.rs · settings/key_leak_tests.rs | 준비(`Prefs.order`·DTO order 삭제) | D8a |

### F19
| 이름 | Files | T | 앞 |
|---|---|---|---|
| R0 med | assets/mod.rs · 새 assets/commands.rs | 기존 assets 시험 통과 | — |
| R1 | assets/mod.rs · assets/commands.rs · storage/tmp.rs · handlers.rs · 새 assets/retain_tests.rs | T19.5(백엔드 — 남길 키 밖만 지움, 인쇄 그림 그대로) | R0 |
| R2 | 새 generate/resultStore.ts · 새 generate/resultStore.test.ts · ipc/assets.ts | T19.4(목록 교체 규칙 — 1안 이상 성공 때만) | R1 |
| R3 | generate/Attachments.tsx · generate/Attachments.test.tsx | T19.5(화면 — 떠나도 목록 첨부 유지) | R2 |
| R4 | generate/ResultGallery.tsx · generate/VariantCard.tsx · generate/result.test.tsx | T19.1(클릭 = 선택만) | R2·DF0 |
| R5 | generate/ResultGallery.tsx · generate/result.test.tsx | T19.2(편집 버튼·생성 1회) | R4 |
| R6 | generate/ResultGallery.tsx · generate/resultStore.ts · generate/result.test.tsx | T19.3(같은 시안 → 앞 프로젝트, 지웠으면 새로) | R5 |
| R7 | generate/VariantCard.tsx · generate/result.test.tsx | T19.6(키보드·더블클릭) | R5 |
| R8 | generate/useGenerateJob.ts · generate/JobArea.tsx · generate/GenerateScreen.tsx · generate/job.test.tsx | T19.4(화면 — 탭 오가도 유지, 생성 중 앞 목록 잠금) | R6·DF3(JobArea) |

R4~R7 은 같은 파일 묶음이라 한 발주로 합쳐도 된다(메인 판단 — 합치면 T 가 넷).

### F20
| 이름 | Files | T | 앞 |
|---|---|---|---|
| P0 med | fonts/store.rs · 새 fonts/store_tests.rs | 기존 fonts 시험 통과 | — |
| P1 | 새 render/font_scan.rs · 새 font_scan_tests.rs · render/font_info.rs · render/lib.rs | T20.2(fsType·비트맵·가변·한글 판정 — 순수) | — |
| P2 | 새 render/ttc_face.rs · 새 ttc_face_tests.rs · render/lib.rs | T20.1(TTC face 떼어 낸 바이트가 font_info·layout·PDF 에서 그 face) — Q1 권장안일 때만 | P1(lib.rs) |
| P3 | platform/mod.rs · platform/linux.rs · platform/other.rs · platform/windows.rs · platform/mod_tests.rs | T20.5(폴더 목록 — 못 읽는 폴더는 빈 목록) | — |
| P4 | shared/limits.json · crates/core/src/limits.rs · src/domain/limits.ts | 준비(새 상한 3개 + `fontFileMaxBytes`) | — |
| P5 | 새 fonts/pc.rs · 새 fonts/pc_tests.rs · fonts/mod.rs | T20.1(목록 — TTC face 마다·한글 위·이름순·링크·개수 상한·손상 파일 건너뜀) | P1·P3·P4 |
| P6 | 새 fonts/pc_commands.rs · 새 fonts/pc_commands_tests.rs · fonts/store.rs · fonts/mod.rs · handlers.rs | T20.7(복사 명령 경계) | P0·P2·P5 |
| P7 | fonts/pc_commands_tests.rs · fonts/layout_tests.rs | T20.3(백엔드 — 원본 지워도 layout_bundle 바이트 같음) | P6 |
| P7b | fonts/pc_commands.rs · fonts/pc_commands_tests.rs | T20.4(백엔드 — 내장 패밀리·내 폰트 패밀리+굵기 제외, 복사 직후 PC 응답에서 빠짐) | P7 |
| P8 | ipc/fonts.ts · 새 features/fontPick/FontPicker.tsx · 새 usePcFonts.ts · 새 index.ts · 새 FontPicker.test.tsx | T20.6(검색·묶음 순서·라이선스 줄) | P6·DF0·Q5 |
| P9 | presets/FontField.tsx · presets/BrandKit.tsx · presets/PresetForm.tsx · presets 시험 1개 | T20.4(화면 — 브랜드 킷 저장 때 복사, 묶음 이동) | P8 |
| P10 | editor/PropsPanel.tsx · editor/props.test.tsx | T20.3(화면 — 요소에 적용할 때 복사) | P8 |

### 병렬
- 서로 파일이 안 겹치는 줄기 4개는 동시에 시작 가능: A0·A2 / D1 / R0 / P0·P1·P3·P4 (·DF0).
- 공유 파일: `handlers.rs`(D2·D7·R1·P6), `settings/dto.rs`(A5·D2·D6b-1·D8b), `settings/conn_commands.rs`(D2·D3·D6a·D6b-1·D7), `ipc/settings.ts`(A7·DF1·DF6), `ipc/overview.testkit`(A8·A9·DF1), `generate/JobArea.tsx`(DF3·R8), `jobs/real_cli_bench.rs`(D3·D5) — 같은 때 두 발주에 주지 않는다.
- 문서(명세 popeditor.md 대체 줄 반영·모듈 CLAUDE.md·structure.md)는 메인·documenter 몫으로 이 표에 넣지 않았다.

## 8. 손대지 않아도 되는 것
- `projects`(이미 복사 — F19 에 새 명령 없음), `export`(복사된 PC 폰트는 업로드 폰트), `canvas`(TTC 떼어 내기면 0번만), `jobs` 의 F18 경로(검사는 `model::validate`), codex 규칙(F2 66행), `models-cache.json` 형식, `ai::Inputs.order` 칸 이름, `retry_target` 계산, `storage::copy_asset`, `fonts_layout`·`layout_bundle`.

## 9. 사용자 질문 후보 (권장 답 포함)
- **Q1 TTC 를 복사하는 방법** — 권장: 그 폰트 하나를 떼어 낸 파일로 복사(화면·PNG·PDF 가 같은 face 를 쓰고 저장 형식 변경 없음) / 모음 파일 통째 + 번호 기억(명세 문구, render·저장 형식·화면 FontFace 를 함께 바꿔야 함). 사용자에게 보이는 차이: 없음(파일 이름·크기만 다름).
- **Q2 배지 겹침** — 권장: 기본 AI 가 있으면 늘 `기본 AI: <이름>`(못 쓰면 상태 점·title), 기본 AI 없음 + 연결 0 → `AI 연결 안 됨`, 기본 AI 없음 + 연결 ≥1 → `기본 AI 없음` / 연결 0 이면 기본 AI 가 있어도 `AI 연결 안 됨`.
- **Q3 PC 폰트 이름 모양 미리보기** — 권장: v0.2.0 은 없음(복사된 내 폰트만 모양) / 목록 id 로만 OS 파일을 내주는 새 영역 추가(보안 검토·웹뷰 파서 노출) / F21 목업에서 다시 묻기.
- **Q4 Linux 폰트 폴더** — 권장: fontconfig 기본 4곳 고정 / fontconfig 설정(XML·conf.d)까지 읽기 / `fc-list` 실행 결과 쓰기(외부 실행).
- **Q5 폰트 고르기 칸을 새 feature `features/fontPick/` 으로 합칠지**(경계 변경) — 권장: 합침(presets·editor 가 index 로만 씀) / presets 안 하위 폴더로 두고 editor → presets 간선 추가 / 두 곳에 따로 구현.
- **Q6 가변 폰트** — 권장: 기본 인스턴스 한 줄로 넣음(출력 실측 통과) / 목록에서 뺌.
- (메인 결정 후보) 기울임 face 제외 · 낮춤 규칙 Rust·TS 공용 시험 표 · `fontFileMaxBytes` 를 limits.json 으로 옮김.

## 10. [모름]
- 웹뷰(WebView2·WebKitGTK)의 FontFace 가 TTC 를 받는지, 받으면 몇 번 face 를 쓰는지(Q1 권장안이면 필요 없음).
- 차가운 디스크·Windows 에서의 훑기 시간·파일 수(Windows 머신 실측 없음).
- 쓰는 곳 없는 문구 키를 막는 시험이 있는지(DF0 를 따로 둘 수 있는지).
- 가변 폰트 기본 인스턴스의 `wght` 좌표와 OS/2 usWeightClass 가 다른 폰트에서 화면(FontFace weight 서술자)과 출력 모양이 어긋나는지.
