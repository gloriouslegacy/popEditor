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

## 11. F21 화면 배치 — 구현 분할 (architect 2026-12-17)

근거: 명세 v020.md F21(93·97행)·F18·F22·F7(160행 "선택한 요소 우선 전달", 예시 버튼은 채우기만)·F8(183행 "확대·축소 범위 밖") · ui.md · 목업 `v2-editor-a`·`v2-generate`(aipanel 공통 블록)·`v2-home`·`v2-projects`·`v2-presets`·`v2-export`·`v2-settings-{ai,general,skills}` 머리 주석 · features·chip·shell·ui 안내 파일 · 코드 줄 수 [실측 wc]. 위 §0~§10 은 고치지 않았다.

### 11-0. 결론 (메인이 읽을 칸)
- **새 모듈 없음.** 공용 부품은 두 자리로 나눈다 [제안]: ① 업무 규칙 없는 틀 = `ui/`(AiPanel·PromptCard·useMenuButton — ui 규칙 "두 화면 이상에서 쓰일 때만 올린다"에 맞음) ② 연결·모델 고르기 = `features/settings/chip/`(ConnMenu·ModelMenu·AiPick 이 **ConnChip·ConnPopover 를 대체**, 규칙 connChoice·providerError·aiStore 를 그대로 씀). settings index 의 공개 이름이 `ConnChip` → `AiPick` 으로 바뀜(공개 진입점 변경 — Q11).
- **§7 과 합치는 것**: A8(칩 팝업 강도 버튼 T18.5) → VM2 로, DF2(칩 자동 줄 없음 T22.2) → VM1 로 흡수(곧 지울 ConnPopover 를 두 번 고치지 않음). DF3·DF4·DF8 은 남기되 ConnChip 대신 AiPick 이 들어간 뒤(VM4·VM5) 실행.
- **선행**: ui.md 갱신(F21 절차 3 "승인 → ui.md 갱신 → 구현", 지금 ui.md 는 2026-12-10 배치 그대로 [실측]) = W0 documenter. 문구는 §11-4 키를 DF0 에 합침(새 키만, 기존 키 값 변경은 그 화면 발주에서 시험과 함께).
- 발주 **41건**(documenter 1 · 공용 V 5 · 메뉴 VM 6 · 편집기 VE 6 · 시안 생성 VG 6 · 설정 VS 7 · 홈·프로젝트·프리셋·출력 8 · 마감 VZ 2), §7 에서 2건 흡수(A8·DF2), DF0 은 §7 것을 넓힘. Q7 이 "넣음"이면 +8~10.
- 가장 비싼 문제: ① 목업에만 있고 F 에 없는 동작 10가지(확대·축소는 F8 사용자 확정과 충돌, 편집기 `+` 첨부는 F7 "이미지 파일을 보내지 않음"과 충돌) — Q7~Q10 답 전에는 그 줄을 발주하지 않는다 ② 칩 시험(T5.11·T7.9·T12.20·T12.21)이 `connChip` 단추에 묶여 있어 VM4·VM5 에서 다시 씀 ③ 350줄·CSS 300줄 넘을 파일 9개(§11-3).

### 11-1. 공용 부품 자리
| 부품 | 자리 | 무엇이 바뀔 때 수정되는가 | 대체·관계 |
|---|---|---|---|
| `AiPanel`(+module.css) | `ui/` 새 | AI 패널 틀(머리 아이콘·제목·접기 단추 `aria-expanded`, 본문만 스크롤, 맨 아래 고정 칸 slot) 모양 | 지금 ChatPane `.chat`·GenerateForm `.ask` 틀. 접힘 상태는 컴포넌트 메모리(저장 없음) [제안] |
| `PromptCard`(+module.css) | `ui/` 새 | 입력 카드 모양: 위 slot(스킬 칩)·여러 줄 입력(ref·props 통과 — 스킬 comboProps 를 부른 쪽이 넘김)·아래 줄 왼쪽 slot(`+`)·글자 수 `n/max`·오른쪽 보내기/멈춤(`busy` 면 멈춤 아이콘·이름 = `stopLabel`) | 지금 Composer·PromptField 의 입력 상자. ipc·업무 규칙 없음 |
| `useMenuButton`(+Menu.module.css·test) | `ui/` 로 옮김 (지금 `settings/skills/useMenuButton.ts` [실측]) | 단추+메뉴 키보드·위로 열기·닫힘 포커스 | 쓰는 곳: 스킬 가져오기(지금)·구독 카드 `⋯`·키 카드 `⋯`·연결·모델 메뉴·(Q7 이면) 프로젝트 카드 `⋯`. CSS 가 Skills.module.css 에 묶여 있어 떼어 옮김 |
| `ConnMenu` | `settings/chip/` 새 | 연결 메뉴: 묶음 제목 구독·API 키·무료, 7종 모두 보이고 못 쓰는 연결은 회색(`aria-disabled`)+상태 글자, ✓, `모델 관리…`. 자동 줄 없음 | ConnPopover 의 연결 묶음 대체. 판정은 connChoice 새 `menuRows(ov)`(7종 + usable + 상태 키) |
| `ModelMenu` | `settings/chip/` 새 | 모델 메뉴: `모델` 앞 4개 ✓ → `추론 강도 >`(그 모델이 지원하는 것만, `modelRules.effortsFor`) → 목록이 4개 넘으면 `더 많은 모델 >` → `이번 요청에만 적용됩니다.`. 하위 메뉴 →·← 키는 이 파일 안(쓰는 곳 하나라 ui 로 안 올림) | ConnPopover 의 모델 줄·EffortRow 대체 |
| `AiPick`(+module.css) | `settings/chip/` 새 | 카드 밖 아래 줄: 왼쪽 `<연결> ▾`·오른쪽 `<모델> <강도> ▾`, 값 맞추기(`fitValue` — ConnChip 에서 옮김)·열 때 `refreshModels()` | **ConnChip 대체**(settings index 에서 `AiPick` 재수출, `ConnValue` 타입은 connChoice.ts 로) |
| `EditorToolbar` | `editor/` 새 | 위 얇은 도구 줄 구성(이름·프리셋·다시 적용·되돌리기·빠른 서식·편집 토글·템플릿 저장·출력) | EditorScreen `.bar` 를 뗌(240줄 [실측]) |
| `ChatComposer` | `editor/` 새 | 편집기 입력 규칙(1000자·providerError·스킬·보내기) | ChatPane 안 Composer 를 뗌(217줄 [실측]) |
| `useAttachments`·`AttachList` | `generate/` 새 | 첨부 가져오기·붙여넣기·남기기(규칙) / 입력 위 작은 목록·빼기(모양) | Attachments.tsx(306줄 [실측]) 를 둘로 |
| `GenerateTalk` | `generate/` 새 | AI 패널 대화 줄(보낸 프롬프트 + 상태 답 `시안을 만들고 있습니다.` 등) — 작업 상태에서 계산, 저장 없음 | 새 |
| `subActions.ts`(+test) | `settings/` 새, 순수 | F21 표: 구독 상태 9종 → 주 버튼 하나·`⋯` 항목 | SubCard 안 분기 대체 |

포기하는 것: 틀(ui)과 고르기(chip)가 나뉘어 두 화면이 각자 "AiPanel + PromptCard + AiPick" 을 조립한다(조립 코드 두 벌, 각 30줄 안팎 [추정]). 대신 생성(프리셋·시안 수·첨부 줄·시안 만들기=보내기·멈춤=취소)과 편집기(1000자·선택 요소·대화 기록)의 차이를 각 화면이 가진다.

**대안 B — 새 feature `features/aiPanel/`** 이 틀·카드·스킬 칩·AiPick 을 모두 조립하고 generate·editor 가 내용만 넘김. 얻는 것: 조립 한 벌, 두 화면 모양이 어긋날 여지 없음. 포기: 새 모듈 경계(사용자 확인), aiPanel → settings 간선, 두 화면 차이(첨부·옵션 줄·바쁨 처리·글자 수)를 props 로 다 받아 인터페이스가 넓어짐(두 번째 구현체가 없는 추상화). → 권장 A.

### 11-2. 발주 표
열: 이름 · Files(수정·새, ≤5) · T · 앞. `med` = 기계적. 새 T 제안: **T21.7** AI 패널 틀(머리·접기·본문만 스크롤·입력 맨 아래 고정) / **T21.8** 입력 카드(칩·글자 수·`+`·보내기↔멈춤 이름) / **T21.9** 연결 메뉴(7종·회색·상태 글자·✓·모델 관리…) / **T21.10** 모델 메뉴(✓·추론 강도 하위·더 많은 모델·이번 요청에만·키보드 →←Esc) / **T21.11** 시안 생성 보내기 = 만들기, 멈춤 = 취소 하나(진행 상자 취소 없음) / **T21.12** 편집기 도구 줄(아이콘 단추 이름·편집 패널 토글 `aria-pressed`·주 버튼 출력 하나) / **T21.13** 빠른 서식(글자 요소에서만, 속성 패널과 같은 범위 규칙, 굵게 400↔700) / **T21.14** 구독 카드 상태별 주 버튼·`⋯`(F21 표). 화면 대조는 T21.2(<화면>).

#### 선행·공용
| 이름 | Files | T | 앞 |
|---|---|---|---|
| W0 documenter | docs/design/ui.md | F21 절차 3(배치·AI 패널·메뉴·도구 줄·새 토큰·바뀐 문구 날짜) | Q7~Q11 답 |
| DF0(확장) | shared/messages.ko.json · messages.en.json | T14.1 — §7 DF0 키 + §11-4 새 키 | Q7~Q10 답(Q 에 걸린 키는 뺌) |
| V0 | ui/tokens.css · ui/global.css | T21.4(새 토큰 `--well`·`--shadow-card` 두 테마 대비 — 목업 값) | W0 |
| V1 med | ui/Icon.tsx · ui/Icon.test.tsx | 준비(아이콘 추가: stop·fold·panel·sync·undo·bold·check·spark, 개수 시험 갱신) | — |
| V2 med | 새 ui/useMenuButton.ts · 새 ui/useMenuButton.test.tsx · 새 ui/Menu.module.css · settings/skills/ImportMenu.tsx · settings/skills/Skills.module.css | 준비(옮김, 스킬 시험 그대로 통과 — 옛 파일 삭제 포함) | — |
| V3 | 새 ui/AiPanel.tsx · 새 AiPanel.module.css · 새 AiPanel.test.tsx | T21.7(틀) | V0·V1 |
| V4 | 새 ui/PromptCard.tsx · 새 PromptCard.module.css · 새 PromptCard.test.tsx | T21.8 | V0·V1 |

#### 연결·모델 메뉴 (§7 A8·DF2 흡수)
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VM1 | chip/connChoice.ts · chip/connChoice.test.ts · 새 chip/ConnMenu.tsx · 새 chip/ConnMenu.test.tsx · 새 chip/AiPick.module.css | T21.9 + T22.2(칩 자동 줄 없음) | DF1·V2·DF0 |
| VM2 | 새 chip/ModelMenu.tsx · 새 chip/ModelMenu.test.tsx · chip/AiPick.module.css | T21.10 + T18.5(강도 = 그 모델 것만, null = 맞춘 값 ✓) | A7·VM1 |
| VM3 | 새 chip/AiPick.tsx · 새 chip/AiPick.test.tsx · chip/connChoice.ts(`ConnValue` 옮김) · settings/index.ts | T12.20 대체(값 맞추기 — 없을 때만 기본, 고른 연결 유지, 사라진 모델·강도 null) | VM2 |
| VM4 | generate/GenerateForm.tsx · generate/model.test.tsx · generate/provider.test.tsx | T21.5(T5.11·T12.21 이 AiPick 으로 통과) | VM3 |
| VM5 | editor/ChatPane.tsx · editor/chip.test.tsx · editor/chat.test.tsx | T21.5(T7.9·T7.12 이 AiPick 으로 통과) | VM3 |
| VM6 med | chip/ConnChip.tsx · chip/ConnPopover.tsx · chip/ConnPopover.test.tsx · chip/Chip.module.css · settings/index.ts | 준비(쓰는 곳 0 → 삭제) | VM4·VM5 |

이어서 §7 의 DF3(Files 그대로, 칩 = AiPick)·DF4·DF8 을 실행한다(VM4·VM5 뒤).

#### 편집기
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VE1 med | editor/EditorScreen.tsx · 새 editor/EditorToolbar.tsx | 준비(막대 떼기, editor·undo 시험 통과) | — |
| VE2 | editor/EditorToolbar.tsx · editor/EditorScreen.tsx · editor/Editor.module.css · 새 editor/toolbar.test.tsx | T21.12(편집 패널 접으면 캔버스 맞춤 배율 다시 계산) | VE1·V1 |
| VE3 | editor/EditorToolbar.tsx · editor/fieldRules.ts · editor/toolbar.test.tsx | T21.13(폰트 = fontPick 의 FontPicker) | VE2·P8·P10 |
| VE4a med | editor/ChatPane.tsx · 새 editor/ChatComposer.tsx | 준비(Composer 떼기, chat·chip·skills 시험 통과) | VM5·DF4 |
| VE4b | editor/ChatPane.tsx · editor/ChatComposer.tsx · editor/Chat.module.css · editor/EditProgress.tsx · 새 editor/panel.test.tsx | T21.7(편집기 — 소개 제목·2줄·제안 3개 채우기만·`/ 스킬 불러오기`·대화·맨 아래 카드) | VE4a·V3·V4 |
| VE5 | editor/LayersList.tsx · editor/PropsPanel.tsx · editor/Panels.module.css · editor/props.test.tsx | T21.2(편집기 오른쪽 `편집` 패널 — 요소 n개·묶음 텍스트·위치·크기·글자·색) | P10·VE2 |

#### 시안 생성
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VG0 med | generate/Attachments.tsx · 새 generate/useAttachments.ts · 새 generate/AttachList.tsx | 준비(규칙·모양 떼기, Attachments 시험 통과) | R3 |
| VG1 | generate/GenerateScreen.tsx · generate/GenerateForm.tsx · 새 generate/GeneratePanel.module.css · generate/Generate.module.css · generate/screen.test.tsx | T21.7(시안 생성 — 머리·소개·제안 3개·옵션 줄 프리셋·시안 수·첨부 사진·카드·연결 줄·안내) | VG0·V3·V4·DF3·R8 |
| VG2 | generate/GenerateForm.tsx · generate/AttachList.tsx · generate/useAttachments.ts · generate/Attachments.test.tsx | T5.14·F5 끌어 놓기 유지(`+` 메뉴 = 파일에서 추가… · 클립보드에서 붙여넣기, 끌어 놓기 = AI 패널) | VG1·V2 |
| VG3 | generate/GenerateForm.tsx · generate/JobArea.tsx · generate/ProgressPanel.tsx · generate/job.test.tsx | T21.11 | VG1 |
| VG4 | 새 generate/GenerateTalk.tsx · 새 generate/talk.test.tsx · generate/GenerateForm.tsx | T21.2(시안 생성 대화 줄 — 보낸 프롬프트·진행·성공 n개·실패 답) | VG3 |
| VG5 | generate/ResultGallery.tsx · generate/TemplateGallery.tsx · generate/FailPanel.tsx · generate/ResultGallery.module.css · generate/TemplateGallery.module.css | T21.2(시안 생성 오른쪽 — `시안 비교` 머리 + `이 시안으로 편집` 주 버튼·고른 안 글·빈 상태·실패 상자·템플릿) | R7·R8·VG1 |

#### 설정
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VS1 | 새 settings/subActions.ts · 새 settings/subActions.test.ts | T21.14(규칙 표) | — |
| VS2 | settings/SubCard.tsx · settings/SubCard.module.css · 새 settings/SubCard.menu.test.tsx | T21.14(화면 — 한 줄 이름·상태·주 버튼·`⋯`, 아래 줄 모델·강도) | VS1·V2·DF6 |
| VS3 | settings/KeyCard.tsx · settings/FreeCard.tsx · settings/SubCard.module.css · 새 settings/keyDelete.test.tsx | T21.2(설정 AI 키 카드 — `⋯` `키 삭제…` → 줄 안 `삭제할까요?`·삭제·취소) | VS2 |
| VS4 | settings/AiSection.tsx · settings/DefaultAiPick.tsx · settings/Settings.module.css · settings/AiSection.test.tsx | T21.2(설정 AI — 기본 AI 회색 줄 `모델 · 추론 강도`·연결 이름 `<이름> 구독` 등) | DF5·VS3 |
| VS5 | settings/GeneralSection.tsx · settings/AboutSection.tsx · settings/Sections.module.css · settings/sections.test.tsx · settings/AboutSection.test.tsx | T21.2(설정 일반·정보 — 묶음 모양·AI 대화·업데이트·오픈 소스) | DF0 |
| VS6 | settings/skills/SkillsSection.tsx · skills/SkillRow.tsx · skills/skillsUi.tsx · 새 skills/SkillList.module.css · skills/SkillsSection.test.tsx | T21.2(설정 스킬 — `가져오기 ▾`·`새 스킬` 주 버튼·묶음 제목+개수·줄 단순화·`검색어 지우기`) — 스킬 팝업 줄 `제목 + 설명` 은 skillPick/SkillPopup.tsx 한 줄이라 여기 묶지 말고 VS6b(SkillPopup.tsx·Pick.module.css·SkillPick.test.tsx) | V2 |

#### 홈·프로젝트·프리셋·출력
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VH1 | home/HomeScreen.tsx · home/RecentProjects.tsx · home/Home.module.css · home/HomeScreen.test.tsx | T21.2(홈 — 0개 두 줄) | DF0 |
| VJ1 | projects/ProjectsScreen.tsx · projects/ProjectCard.tsx · projects/RenameDialog.tsx · projects/Projects.module.css · 새 projects/cardMenu.test.tsx | T21.2(프로젝트 — 카드 `⋯` 이름 바꾸기·삭제, 손상 카드 삭제만, 삭제 확인 한 문장) | V2 |
| VP1 | presets/PresetsScreen.tsx · presets/PresetList.tsx · presets/PresetForm.tsx · presets/PresetForm.module.css · 새 presets/PresetTabs.module.css | T21.2(프리셋 — 위 막대·절 이동 탭 가독성·빈 목록) | P9·FontList 삭제(아래 주) |
| VP2 | presets/FormFields.tsx · presets/BrandKit.tsx · presets/BrandKit.module.css · presets/presets.test.tsx | T21.2(프리셋 묶음 — 묶음 제목 상자·`로고 추가`·`문구 추가`·`저장하는 중…`) | VP1 |
| VX1 med | features/export/Export.module.css · 새 export/ExportPanel.module.css · export/ExportScreen.tsx | 준비(CSS 나누기 286줄 [실측]) | — |
| VX2 | export/ExportScreen.tsx · export/FormatPicker.tsx · export/OutputFields.tsx · export/PrintPanel.tsx · export/ExportPanel.module.css | T21.2(출력 — 왼쪽 미리보기·오른쪽 묶음 형식·품질·비디오월 분할·저장·인쇄·아래 고정 주 버튼) | VX1 |
| VX3 | export/FileList.tsx · export/ExportScreen.tsx · export/exportRules.ts · export/screen.test.tsx | T21.2(출력 결과 — 저장 실패 상자 제목·경로·안내·다음 행동, `만든 파일 n개`·`저장한 파일 n개`) | VX2 |
| VX4 | export/ExportScreen.tsx · export/exportRules.ts · 새 export/preview.test.tsx · export/Export.module.css | T21.2(출력 미리보기 — `PDF 페이지 mm`·`실제 크기 mm`·`분할 선 보기`·`한 칸 px`) | VX2 |

#### 마감
| 이름 | Files | T | 앞 |
|---|---|---|---|
| VZ1 | 새 src/test/keyboard.test.tsx(화면별 Tab 순서·메뉴 →←Esc) | T21.3 | 화면 발주 모두 |
| VZ2 runner | (쓰기 없음) `guide:shots` 다시 찍기·en 1024×700 캡처 확인 | T21.6·T21.2(가이드 캡처) | VZ1 |

주: F20 "프리셋 화면의 폰트 표는 없앰"(v020.md 65행)은 §7 에 발주가 없다 [실측 §7 표] — P9 뒤 `presets/FontList.tsx`·`FontList.test.tsx`·`FontList.module.css` 삭제 발주(med)를 메인이 §7 F20 에 더해야 VP1 이 옛 표를 다시 다듬지 않는다.

#### 순서·병합 (§7 과 겹치는 파일)
| 파일 | §7 발주 | §11 발주 | 순서 |
|---|---|---|---|
| chip/ConnPopover.tsx·test | A8·DF2 | VM1·VM2·VM6 | **A8·DF2 를 VM1·VM2 로 흡수**(실행하지 않음) |
| chip/connChoice.ts·test | DF1 | VM1·VM3 | DF1 → VM1 → VM3 |
| settings/index.ts | DF2(autoTarget 삭제) | VM3·VM6 | DF1 에 autoTarget 재수출 삭제를 옮기거나 VM6 에서 함께 |
| generate/GenerateForm.tsx | DF3 | VM4·VG1~VG4 | VM4 → DF3 → R8 → VG1 → VG2·VG3 → VG4 |
| generate/JobArea.tsx | DF3·R8 | VG3 | DF3 → R8 → VG3 |
| generate/ResultGallery·VariantCard | R4~R7 | VG5 | R7 뒤 |
| generate/Attachments.tsx | R3 | VG0 | R3 → VG0 |
| editor/ChatPane.tsx·chip.test·chat.test | DF4·DF8 | VM5·VE4a·VE4b | VM5 → DF4 → DF8 → VE4a |
| editor/PropsPanel.tsx | P10 | VE5 | P10 → VE5 |
| editor/EditorToolbar(폰트 칸) | P8 | VE3 | P8 → VE3 |
| settings/SubCard.tsx·test | DF6 | VS2 | DF6 → VS2 |
| settings/AiSection·DefaultAiPick | DF5·A9 | VS4 | DF5·A9 → VS4 |
| settings/ConnBadge(상태줄) | DF7 | — | F21 은 모양 바꿀 것 없음(목업 배지 = DF7 규칙) |
| presets/FontField·BrandKit·PresetForm | P9 | VP1·VP2 | P9 → FontList 삭제 → VP1 → VP2 |
| shared/messages.*.json | DF0 | DF0(확장) | 한 번에. 기존 키 **값** 변경은 그 화면 발주에서 시험과 함께 |
| 병렬 줄기 | — | V1·V2·VE1·VS1·VX1 은 서로·§7 과 파일이 안 겹쳐 바로 시작 가능 | — |

### 11-3. 350줄(CSS 300) 넘을 파일 — 사전 분할
| 파일 | 지금 [실측] | 조치 |
|---|---|---|
| editor/EditorScreen.tsx | 240 | VE1 — 도구 줄을 EditorToolbar.tsx 로(빠른 서식·토글이 +80 [추정]) |
| editor/ChatPane.tsx | 217 | VE4a — ChatComposer.tsx 로 |
| generate/Attachments.tsx | 306 | VG0 — useAttachments.ts·AttachList.tsx 로(`+` 메뉴·끌어 놓기 자리 변경이 더해짐) |
| generate/Generate.module.css | 270 | VG1 — 패널 규칙은 새 GeneratePanel.module.css, 옛 폼·goBar 규칙 삭제 |
| features/export/Export.module.css | 286 | VX1 — 오른쪽 패널을 ExportPanel.module.css 로 |
| settings/skills/Skills.module.css | 289 | V2 에서 메뉴 규칙을 ui/Menu.module.css 로 빼고, VS6 목록 규칙은 SkillList.module.css |
| presets/PresetForm.module.css | 227 | VP1 — 탭·위 막대는 PresetTabs.module.css |
| settings/SubCard.tsx | 243 | DF6(↑↓ 삭제) 뒤 VS2 가 +`⋯` 메뉴 — 300 넘으면 로그인 코드 칸을 `SubLogin.tsx` 로 [추정, VS2 반환 때 판정] |
| 시험: editor.test 354·undo.test 369·Attachments.test 389·KeyCard.test 358·SubCard.test 343·projects.test 314 | — | 새 시험은 새 파일(toolbar·panel·cardMenu·keyDelete·SubCard.menu·talk·preview) |

### 11-4. 새 문구 키 초안 (DF0 용, ko / en — 키 이름은 [제안], en 은 ui.md English 규칙)
새 키 — 공통 AI 패널: `L_AIP_FOLD` AI 패널 접기 / Collapse AI panel · `L_AIP_UNFOLD` AI 패널 펼치기 / Expand AI panel · `L_AIP_SKILL_LOAD` / 스킬 불러오기 / / Load a skill · `L_AIP_CONN` 연결 / Connection · `L_AIP_MODEL` 모델·추론 강도 / Model and effort · `L_AIP_MODELS` 모델 / Models · `L_AIP_MORE_MODELS` 더 많은 모델 / More models · `L_AIP_ATTACH_FILE` 파일에서 추가… / Add from file… · `L_AIP_ATTACH_PASTE` 클립보드에서 붙여넣기 / Paste from clipboard (`+` 메뉴 — 메인 결정 후보). `이번 요청에만 적용됩니다.` 는 기존 `L_CONN_NOTE_ONCE` 재사용 [실측].
- 편집기: `L_EDIT_INTRO_TITLE` AI로 포스터 다듬기 / Refine the poster with AI · `I_EDIT_INTRO` 고칠 곳을 적거나 바로 물어볼 수 있습니다. / Describe what to change, or just ask. · `I_EDIT_INTRO_SEL` 요소를 고르면 그 요소부터 고칩니다. / Select a layer to change it first.(F7 160행 "선택한 요소 우선 전달"과 맞음 [실측]) · `L_EDITOR_SIDE` 편집 / Edit panel · `L_EDITOR_SIDE_TITLE` 편집 패널 열기·닫기 / Show or hide the edit panel · `L_EDITOR_FONT_SIZE` 글자 크기 / Font size · `L_EDITOR_BOLD` 굵게 / Bold · 속성 묶음 `L_PROPS_GROUP_TEXT` 텍스트 / Text · `L_PROPS_GROUP_BOX` 위치·크기 / Position and size · `L_PROPS_GROUP_FONT` 글자 / Type · `L_PROPS_GROUP_COLOR` 색 / Color(이미 있는 키는 재사용 [모름 — DF0 에서 grep]).
- 시안 생성: `L_GEN_INTRO_TITLE` AI로 시안 만들기 / Create designs with AI · `I_GEN_INTRO` 만들 홍보물을 적으면 시안을 여러 개 만듭니다. / Describe the promo to get several designs. · `I_GEN_INTRO_PHOTO` AI는 사진을 만들지 않으니 상품 사진을 넣어 주세요. / AI doesn't create photos. Add your product photos. · `L_GEN_SUGG_XMAS` 크리스마스 할인 포스터, 세로형 / Christmas sale poster, portrait · `L_GEN_SUGG_SPRING` 봄 신상품 입고 안내 포스터 / Spring new arrivals poster · `L_GEN_SUGG_WEEKEND` 주말 한정 특가, 가격을 크게 / Weekend-only deal, big price · `L_GEN_ATTACH_PHOTOS` 첨부 사진 / Photos · `I_GEN_TALK_RUNNING` 시안을 만들고 있습니다. / Creating designs. · `I_GEN_TALK_DONE` 시안 {n}개를 만들었습니다. 오른쪽에서 편집할 시안을 고르세요. / Designs created: {n}. Select one on the right to edit. · `I_GEN_TALK_FAIL` 시안을 만들지 못했습니다. 오른쪽에서 이유를 확인하세요. / Couldn't create designs. Check the reason on the right. · `I_RESULT_PICKED` {name}안을 골랐습니다. / Selected: {name} · `I_GEN_EMPTY_TITLE` 아직 만든 시안이 없습니다 / No designs yet.
- 설정 AI: `L_AI_DEFAULT` 기본 AI / Default AI · `I_AI_DEFAULT_DESC` 시안 생성과 편집기가 처음에 쓰는 AI 입니다. / The AI that Generate and Editor start with. · `L_AI_DEFAULT_PH` 기본 AI 를 고르세요 / Select a default AI · `I_AI_DEFAULT_OFF` 고를 때까지 시안 만들기와 보내기가 꺼집니다. / Generate and Send stay off until you select one. · `L_AI_DEFAULT_DETAIL` 모델 {model} · 추론 강도 {effort} / Model {model}, effort {effort} · `L_CONN_NAME_SUB` {name} 구독 / {name} subscription · `L_CONN_NAME_KEY` {name} API 키 / {name} API key · `L_CONN_NAME_FREE` OpenRouter 무료 / OpenRouter free · `L_CONN_WITH_STATE` {name} ({status}) / {name} ({status}) · `L_SUB_LOGIN_FAILED` 로그인하지 못했습니다 / Couldn't log in · `L_SUB_MORE` {name} 더 보기 / {name} options · `L_KEY_DELETE_MENU` 키 삭제… / Delete key… · `I_KEY_DELETE_ASK` 삭제할까요? / Delete this key? · `L_CONN_TAG_FREE_MODELS` 무료 모델 / Free models (F22 키와 겹치면 §7 DF0 쪽 이름을 씀)
- 설정 일반·정보: `L_GENERAL_GROUP_LOOK` 모양 / Appearance · `L_GENERAL_GROUP_CHAT` AI 대화 / AI chat · `L_GENERAL_GROUP_UPDATE` 업데이트 / Updates · `L_GENERAL_GROUP_SOURCE` 오픈 소스 / Open source · `I_UPDATE_CHECK_FAIL_NEXT` 인터넷 연결을 확인한 뒤 다시 확인하세요. / Check your internet connection, then check again. · `I_UPDATE_NEW` 새 버전 {version} 이 있습니다. / Version {version} is available.
- 설정 스킬: `L_SKILL_GROUP_BUILTIN` 기본 스킬 / Built-in skills · `L_SKILL_GROUP_MINE` 내 스킬 / My skills · `L_SKILL_SEARCH_CLEAR` 검색어 지우기 / Clear search.
- 홈: `I_HOME_EMPTY` 아직 프로젝트가 없습니다. / No projects yet. · `I_HOME_EMPTY_HINT` 새 시안을 만들면 여기에 표시됩니다. / New designs appear here.
- 프로젝트: `L_PROJECT_MORE` {name} 더 보기 / {name} options.
- 프리셋: `L_REQUIRED_TEXT_ADD` 문구 추가 / Add text · `I_PRESETS_EMPTY` 아직 프리셋이 없습니다. / No presets yet. · `L_PRESET_SAVING` 저장하는 중… / Saving… · 묶음 `L_PRESET_GROUP_SIZE` 크기 / Size · `_SPLIT` 비디오월 분할 / Video wall split · `_FORMAT` 형식 / Format · `_FILENAME` 파일 이름 / File name · `_FONTS` 폰트 / Fonts · `_LAYOUT` 배치 규칙 / Layout rules.
- 출력: `L_EXPORT_SAVE_FAIL` 저장하지 못했습니다 / Couldn't save · `I_EXPORT_SAVE_FAIL_HINT` 디스크 공간·권한을 확인하세요. / Check disk space and permissions. · `I_EXPORT_SAVE_FAIL_NEXT` 폴더를 바꾸거나 다시 내보내세요. / Change the folder or export again. · `L_EXPORT_MADE` 만든 파일 {n}개 / Files created: {n} · `L_EXPORT_PDF_PAGE` PDF 페이지 {w}×{h} mm / PDF page {w}×{h} mm · `L_EXPORT_REAL_SIZE` 실제 크기 {w}×{h} mm / Actual size {w}×{h} mm · `L_EXPORT_SPLIT_LINES` 분할 선 보기 / Show split lines · `L_EXPORT_TILE` 한 칸 {w}×{h} px / Tile {w}×{h} px · `I_EXPORT_TILES` PNG·JPG 는 전체 1장과 칸마다 1장씩 저장합니다. / PNG and JPG save one full image plus one per tile. · `I_EXPORT_NAME_BUMP` 같은 이름이 있으면 번호를 올립니다. / If the name exists, a number is added. · 묶음 형식·품질·비디오월 분할·저장·인쇄(프리셋 묶음 키 재사용, `품질` 만 새 `L_EXPORT_GROUP_QUALITY` / Quality).
- **값만 바뀌는 기존 키**(그 화면 발주에서 시험과 함께, DF0 에 넣지 않음): `L_GEN_RETRY_OTHER` → 다른 AI 로 다시 ({provider}) / Retry with {provider} · `I_RESULT_PICK` → 편집할 시안을 고르세요. · `I_GEN_KEPT` → …첨부 사진은 그대로 있습니다. · `L_AI_KEY_INTRO`·`L_AI_FREE_INTRO` → 앞 문장만(`L_CONN_NOTE_KEY`·`_FREE` 와 같아짐 — 하나로 합칠지는 메인) · `L_GENERAL_CHAT_FONT` → 글자 크기 · `L_GENERAL_SPELLCHECK` → 맞춤법 검사 · `L_SKILL_ADD` 추가 → 가져오기 / Import · `L_SKILL_NEW` → 새 스킬 / New skill · `L_RENAME` → 이름 바꾸기 · `L_EXPORT_FOLDER_CHANGE` → 폴더 바꾸기 / Change folder · `L_EXPORT_FILES` → 저장한 파일 {n}개 / Files saved: {n} · `L_LOGO_UPLOAD` → 로고 추가 / Add logo · 편집기 예시 3개 값·`L_EDIT_EX_LOGO` 삭제 · `L_EDIT_UNDO_TITLE` → AI 수정 직전으로 되돌립니다 · 프로젝트 삭제 확인 본문 → 한 문장.
- **바꾸지 않음**: `E_SAVE`(백엔드 `error::text_in` 과 다른 화면이 함께 씀 — 출력 실패 상자는 새 키 3개로 나눠 보임).
- Q7~Q10 에 걸린 키(확대 비율·요소 n개·검색·정렬·고지 보기·표시 설정·기본 AI 없음 띠·`프리셋을 저장했습니다 {time}`·사진 첨부 in 편집기)는 답 뒤에 더한다.

### 11-5. 메인 결정 후보 (사용자에게 묻지 않아도 되는 것, 권장)
- 모델 메뉴에 `기본` 줄 없음 — 값 null 이면 그 연결 설정값(강도는 F18 맞춘 값)에 ✓. 포기: "설정값 따르기"로 되돌리는 줄이 없어짐(값은 이번 요청에만이라 영향 작음).
- 편집기도 바쁠 때 카드 보내기 자리 = 멈춤(= 취소), EditProgress 는 경과 초만(시안 생성과 같은 규칙, 목업 공통 블록).
- `+` = 작은 메뉴(파일에서 추가… · 클립보드에서 붙여넣기) — F5 T5.14 의 붙여넣기 버튼을 지킴. 끌어 놓기 받는 칸 = 시안 생성 AI 패널 전체.
- 굵게 = 그 패밀리에 700 이 있을 때만 켬(없으면 끔 + title). 도구 줄 크기 칸 범위 = 속성 패널 `fieldRules` 그대로.
- AI 패널·편집 패널 접힘은 화면 메모리(저장 안 함 — 저장하면 settings.json 칸 추가가 됨).

### 11-6. 사용자에게 물을 것 (권장 답 포함)
- **Q7 목업에만 있고 F 에 없는 새 동작**(F21 조건 "동작 규칙은 그대로 두고 모양만"과 충돌): 편집기 상태줄 확대·축소 슬라이더(F8 183행 "확대·축소는 범위 밖" 2026-12-10 사용자 확정과 정면 충돌) · 상태줄 `요소 n개` · 프로젝트 검색·정렬 · 홈 `기본 AI 없음` 위 띠 · 사용량 팝업 `표시 설정` 링크(설정 창을 절 안 묶음으로 여는 새 계약 — ui/nav·shell 변경) · 정보 절 `오픈 소스 고지`·`고지 보기`(고지 파일 원천 [모름]) · 프리셋 저장 알림을 상태줄로(프리셋 → shell 새 통로). 권장: **모두 이번에 빼고 v0.2.x 후보로 기록** / 고른 것만 새 F 로 명세 후 넣음 / 모두 새 F 로 넣음(발주 +8~10 [추정]).
- **Q8 편집기 입력 카드의 `+`(파일 첨부)** — 권장: **편집기에서는 숨김**(F7 "이미지는 파일을 보내지 않음"과 충돌) / 편집 요청에 사진 첨부를 새 F 로.
- **Q9 Enter 로 보내기**(목업 스크립트, F21 불변 "단축키"와 충돌) — 권장: **넣지 않음**(지금처럼 Enter 줄바꿈·보내기 단추) / Enter 보내기·Shift+Enter 줄바꿈(한글 조합 중·스킬 팝업 열림 땐 무시).
- **Q10 추론 강도 `최대` 없앰**(설정 AI 목업 주석, F18 불변 "Codex 규칙 F2 66행"과 충돌) — 권장: **그대로 둠** / 없앰(저장된 max 는 읽을 때 매우 높음, F2 66행 바꿈).
- **Q11 공용 부품 자리**(공개 진입점 변경) — 권장: **A — 틀은 `ui/`(AiPanel·PromptCard·useMenuButton), 고르기는 `settings/chip/`(AiPick 이 ConnChip 대체)** / B — 새 feature `features/aiPanel/` 이 모두 조립.

### 11-7. 손대지 않아도 되는 것
- 백엔드 전부(F21 은 화면만 — 명령·저장 형식 변경 0), `canvas/`, `ipc/`(VM·VG 는 기존 함수만), `shell/`(탭 줄·상태줄 배치는 목업과 같음 — Q7 이 "넣음"이면 StatusBar·nav 가 바뀜), `settings/usage/`(Q7 링크 제외), `skillPick` 규칙(useSkillField·useSkillTrigger), `connChoice.requestChoice`·`providerError`, `useGenerateJob`·`useEditJob`·`useAutosave`.

### 11-8. [모름]
- 목업 `setwin` 틀과 지금 SettingsWindow 의 차이(설정 창 틀 자체는 비교하지 않음 — VS5 발주 때 implementer 가 대조).
- 기존 카탈로그에 속성 묶음·프리셋 묶음 이름 키가 이미 있는지(DF0 에서 grep 후 재사용).
- `{i}/{n}` 출력 진행 표시는 백엔드가 파일 단위 진행 이벤트를 주는지 확인 전 — 없으면 Q7 묶음(새 동작)으로 옮김.
