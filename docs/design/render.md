# render 편집 화면 렌더와 출력 렌더의 일치(줄바꿈·폰트 메트릭)
상태: 확정      날짜: 2026-12-04

## 조건

- F8 편집 값이 저장·출력(F9)에 같은 값으로, 텍스트 넘침 → 상자 높이 확장, 없는 글자 → 그 글자만 Pretendard + "대체 폰트".
- F9 완료 기준 "같은 시안의 편집기 표시와 PNG 출력에서 텍스트 줄바꿈 위치가 같다"(T9.8). PNG·JPG 해상도 그대로·sRGB, 타일 분할, PDF mm·선택 가능한 벡터 텍스트·폰트 서브셋·도형 벡터·이미지 원본 해상도, .ai = 같은 내용 PDF, 포함 금지 폰트 → 윤곽선. 해상도 최대 16384×16384.
- F5 카드 미리보기·F10 목록 썸네일도 같은 렌더를 따른다(baseline D7). F11 내장 2종·업로드 폰트가 편집기·PNG·PDF·.ai 에 같은 글꼴·굵기.
- C1 Tauri 2(화면 WebView), C9·V5 Windows(WebView2=Chromium) → Linux(WebKitGTK)·Mac(WKWebView)·Android(Chromium WebView). 개발은 Linux, Windows CI 는 단계 7 직전에만(사용자 결정) → **Linux 에서 확인한 결과가 Windows 결과를 보증해야 한다.**
- S9(3단계 CSV 일괄)는 화면 없이 여러 장을 출력한다. baseline D6 ② 폰트 메트릭 캐시 위치를 여기서 정한다.

## 결정

### R1 렌더 구조 = "레이아웃은 Rust 한 번, 그리기는 두 번" — 지금 도입(단계 4 첫 발주부터, 크레이트 뼈대는 단계 2) (2026-12-04 사용자 승인: Rust 레이아웃 + SVG 화면 + Rust 출력. tiny-skia·krilla 는 [추정] 유지, 스파이크에서 확인)
- **스파이크 결과(2026-12-05, E10, Linux)** [실측]: rustybuzz 0.20 + unicode-linebreak + ttf-parser 0.25 조합 막힘 없음(줄바꿈 골든 11건, 커닝 켬, Noto fi 합자 — Pretendard 는 liga 없음). tiny-skia 0.12 로 1080×1920 PNG 33ms(debug). krilla 0.8.2(기본 기능 끔, layout 글리프를 그대로 draw_glyphs)로 CFF OTF → CID Type 0C·Identity-H·서브셋·ToUnicode, 한글·영문·한자 추출 가능, PDF 11KB. 남은 확인: 업로드 TTF(glyf), 작은 글자 힌팅, 화면 SVG 와 진행폭 0.5px 비교(단계 4), release 시간. 주의: krilla 0.x API 변동·MSRV 1.92
- 새 크레이트 `app/src-tauri/crates/render`(패키지 `popeditor-render`, tauri 의존 없음, core 의존). 입력은 Design + 폰트 바이트 + 이미지 바이트, **파일·시계 I/O 없음**.
  1. `layout`: 텍스트 요소마다 줄 나눔·줄별 기준선 y·줄별 x(정렬 반영)·글꼴 런(대체 폰트 분리)·내용 높이·대체 여부를 계산. 셰이핑 rustybuzz(HarfBuzz 포팅), 글꼴 파싱 ttf-parser 또는 skrifa, 줄 나눔 후보 unicode-linebreak + 한글 맞춤(R2) [추정: 크레이트 조합, 단계 2 하니스에서 확정].
  2. `scene`: Design + 레이아웃 → 그리기 목록(도형 경로·이미지 배치·글리프 런, 모두 캔버스 px 좌표 + 요소 변환 행렬).
  3. `raster`: 그리기 목록 → tiny-skia 픽스맵(PNG·JPG·타일). SVG 이미지는 resvg 로 같은 픽스맵에.
  4. `pdf`: 그리기 목록 → krilla(서브셋 임베드·ToUnicode 로 선택·검색 가능 텍스트·벡터 도형·이미지 원본). SVG 이미지는 krilla-svg 로 벡터 [추정: krilla 기능 범위, 단계 6 하니스에서 확정].
- **화면(편집기·F5 카드·썸네일)은 SVG** 로 그린다: 텍스트는 Rust 레이아웃의 줄을 `<text x y>`(줄마다, 기준선 y, `xml:space=preserve`, 런마다 `font-family` 지정)로 놓기만 하고 **브라우저 줄바꿈을 쓰지 않는다**. 도형은 `<rect>/<ellipse>/<line>/<path>`, 이미지는 `<image preserveAspectRatio>`(cover=slice, contain=meet, fill=none), 회전은 `rotate(r cx cy)`. 선택 테두리·핸들은 HTML 오버레이.
- 화면이 레이아웃을 얻는 길: 명령 `fonts_layout(texts[]) -> layouts[]`(소속 = `fonts` 모듈 — 폰트 바이트를 가진 곳이 render::layout 을 부름, 새 모듈·가로 의존 없음. 텍스트 요소 묶음, 요소 하나 단위로도 호출). 입력이 바뀌는 때(문구·폰트·크기·w·정렬·행간)만 부르고 이동·회전은 다시 부르지 않는다(레이아웃은 요소 좌표계 기준).
- 결과: 줄바꿈 위치는 **구성상 같다**(한 함수가 정함). 남는 차이는 줄 안의 글리프 진행폭(Chromium HarfBuzz vs rustybuzz)뿐 — 같은 폰트 파일이면 같다고 보고 [추정], 하니스로 확인. 차이가 0.5px 를 넘으면 `<text textLength>` 로 Rust 폭에 맞춘다(도입 조건).
- 화면 컴포넌트 위치: 새 화면 모듈 `app/src/canvas/`(`DesignView` — Design + 레이아웃을 props 로 받아 SVG 를 그림, ipc 를 직접 부르지 않음). 의존 `features → canvas → domain`. baseline D2 에 절 추가 필요(경계 변경). 도입: 단계 4(F5 카드) 착수.

### R2 줄바꿈·글자 배치 규칙 — 지금 도입. **되돌리기 어려움(저장된 시안의 보이는 결과가 바뀜)** (2026-12-04 사용자 승인: 띄어쓰기 단위 keep-all, 긴 어절만 글자 단위)
- 줄바꿈 문자 `\n` = 강제 줄바꿈.
- **한글은 어절(띄어쓰기) 단위로만 줄을 나눈다**(CSS `word-break: keep-all` 과 같은 뜻 — UAX#14 에서 한글 음절을 AL 로 맞춤). 한자·가나·라틴은 UAX#14 기본.
- 한 어절이 상자 폭보다 길면 글자(grapheme) 경계에서 나눈다(`overflow-wrap: anywhere`).
- 줄 끝 공백은 폭·정렬 계산에서 뺀다. 자간 0, 커닝·기본 합자 켬.
- 줄 높이 = `lineHeight × size`. 첫 기준선 = 위쪽 + (줄 높이 − (ascent+descent))/2 + ascent(CSS half-leading). ascent·descent 는 **그 요소 주 폰트**의 hhea 값(대체 폰트로 바꾸지 않음).
- 글꼴 대체: 요소 폰트에 없는 글자 → Pretendard(가장 가까운 굵기) → Noto Sans KR → 없으면 빈 상자(.notdef). **OS 시스템 폰트는 절대 쓰지 않는다**(OS 마다 결과가 달라지는 원인 제거). 대체가 1글자라도 있으면 요소 `fallback=true` → "대체 폰트" 배지(저장 안 함, 파생값).
- 컬러 이모지: 지원 안 함(빈 상자). 도입 조건: 사용자가 요구하면 이모지 폰트 내장(설치 파일 크기 증가).

### R3 폰트 공급 — 지금 도입(단계 2 F11)
- 내장 폰트 파일 원천 = `app/src-tauri/resources/fonts/`(정적 굵기 OTF/TTF, 가변 폰트 아님 — PDF 서브셋·윤곽선 처리 단순화). Rust 가 `include_bytes!` 로 내장, 화면은 `popasset://builtin-fonts/<파일>` 로 받는다. **화면 번들(Vite)에 폰트를 따로 넣지 않는다** — 두 벌이면 메트릭이 갈라질 수 있음.
- 내장 굵기 확정(2026-12-04 사용자 승인): Pretendard 400·500·700·900 + Noto Sans KR 400·700(설치 파일 약 +10~15MB [추정]).
- 업로드 폰트: `fonts/<sha256>.<ext>`, 화면은 `popasset://fonts/<키>` 를 `FontFace` 로 등록, 패밀리 이름은 충돌 없게 `pf-<키 앞 12자>` — 레이아웃 런이 그 이름을 그대로 돌려주므로 브라우저 폰트 매칭이 끼어들지 않는다. 화면은 폰트 로드(`document.fonts.load`) 완료 뒤 텍스트를 그린다.
- 폰트 정보 파싱(패밀리·굵기·기울임·OS/2 fsType 포함 허용 여부) = `render::font_info`(단계 2, `fonts` 모듈이 사용). fsType 제한 라이선스(0x0002)·비트맵 전용(0x0200) → "윤곽선" 표시.
- SVG 정리(명세 공통 Q4) = `render::svg_clean`(bytes → bytes, 단계 2 F3 로고부터). SVG 파서를 render 가 이미 갖고(resvg/usvg 계열) presets·assets 가 함께 쓰므로 기능 모듈 사이 가로 의존을 만들지 않는다. baseline D3 의 assets "SVG 정리" 는 호출자로 바뀜.

### R4 출력 세부 — 단계 6(F9) 착수 때 구현, 방향은 지금 확정
- PNG: tiny-skia 로 그리고 `png` 크레이트로 sRGB 청크를 넣어 저장. JPG: 같은 픽셀을 JPEG 인코더(품질 50~100).
- 큰 해상도: 16384² RGBA = 약 1GiB → **가로 띠(예 1024행) 단위로 그려 PNG 를 흘려 쓴다**(같은 장면에 정수 평행이동만 바꿈). 타일(`_r<행>c<열>`)도 같은 방식으로 직접 그린다. JPG 의 띠 단위 인코딩 가능 여부는 [모름] — 하니스로 확인, 안 되면 JPG 최대 메모리 상한을 F9 경고로(명세 변경 질문).
- PDF: 페이지 = px × 72/DPI pt(= px÷DPI×25.4mm). .ai = 같은 PDF 바이트, 확장자만 .ai.
- 포함 금지 폰트 → 그 런의 글리프를 윤곽선 경로로 그림(텍스트 선택 불가) + F9 경고. 같은 레이아웃의 글리프 위치를 그대로 쓰므로 모양은 같다.
- 측정: 명령 끝에 로그 한 줄 `export: run result=ok formats=<n> files=<n> failed=<n> bytes=<n> ms=<경과>`. 부분 실패는 한 줄 더. 경로·파일 이름은 싣지 않는다. 형식별 줄·`job_scope`·px·tiles·fonts·outlined 는 두지 않는다(2026-12-16 메인 결정). `fonts_layout` 은 한 호출이 16ms 를 넘을 때만 Debug 로그.

### R5 폰트 메트릭 캐시(baseline D6 ②) — 지금 도입
- **백엔드**: 폰트 바이트·파싱된 face 를 메모리에 보관(소유 = `fonts`, 처음 쓸 때 읽음). 무효화 = 폰트 업로드·삭제 명령이 그 키를 지움. 셰이핑 결과 캐시는 두지 않는다.
- **화면**: 레이아웃 결과 메모(소유 = `canvas`, 키 = 요소의 텍스트·폰트·크기·w·정렬·행간 + 폰트 목록 버전, 최대 500개 LRU). 폰트 목록이 바뀌면(버전 증가) 전부 버림.
- 디스크 캐시: 도입 안 함. 도입 조건: 하니스에서 500자 텍스트 `fonts_layout` p95 > 16ms.

### R6 그 밖 도입 조건
- 화면 레이아웃을 IPC 대신 WASM(같은 render 크레이트를 웹뷰에서): IPC 왕복 포함 p95 > 16ms 또는 캔버스 안 직접 글자 편집(S4 풀, 커서 위치 계산)이 요구되면.
- 캔버스 안 글자 편집(2단계): 레이아웃이 클러스터별 x 위치를 함께 돌려주도록 확장(선택 필드 추가).
- PDF/.ai 첨부의 배경 사용(C6): 첫 페이지를 가져올 때 PNG 로 바꿔 이미지 요소로 쓴다. 변환 라이브러리는 순수 Rust 렌더러 `hayro`(MIT OR Apache-2.0, 동봉 바이너리 없음, 스스로 실험 단계라 밝힘)로 정함(2026-12-09 사용자 확정). hayro 가 실패하면 동봉한 pdfium(`pdfium-render`, 실행 중 라이브러리 로드)으로 다시 그린다(2026-12-09 사용자 확정). 둘 다 실패하거나 pdfium 라이브러리가 없으면 배경 없이 참고로만 쓰고 카드에 알린다. 그리기는 앱이 자기 실행 파일을 숨은 PDF 그리기 모드로 하나 더 띄운 자식 프로세스에서 한다(2026-12-09 사용자 확정): 입력은 stdin, PNG 는 stdout, 20초 넘거나 비정상 종료면 프로세스 트리를 끊고 참고만(메인 결정). 이 모드는 single-instance·Tauri 시작보다 먼저 `main` 에서 갈라진다. 출력은 한 변 16384·면적 4096×4096 이하로 줄인다(메인 결정). pdfium 바이너리를 어디서 받아 어떻게 고정·검증해 넣을지는 단계 7 번들 전에 정한다(받은 바이너리 실행이라 사용자 확인). 그때 함께 정할 것(보안 검토 2026-12-09): 대비책이 hayro 가 "못 읽음"으로 거절한 입력에도 C++ 파서를 여는 범위(대안: "열었지만 못 그림"에만), Windows DLL 검색 순서(`SetDefaultDllDirectories`), 자식 env 의 `LD_LIBRARY_PATH`·`LD_PRELOAD`, AppImage 에서 2GiB 주소 공간 상한 여유 실측.

## 근거

- 줄바꿈을 한 함수가 정하면 T9.8 이 확률이 아니라 구성으로 성립한다. 브라우저 줄바꿈을 쓰면 WebView2(Chromium)·WebKitGTK·WKWebView 가 서로 다르게 나눌 수 있어, Linux 개발 기기에서 맞춰도 Windows 결과를 보증하지 못한다(CI 를 끝에만 돌리는 결정과 충돌).
- 출력이 웹뷰 없이 Rust 에서 끝나므로 S9 일괄 출력·큰 해상도·Android 를 같은 코드로 덮는다(V5: OS 별 출력 코드 0).
- tiny-skia·resvg·krilla 는 모두 순수 Rust 라 Windows·Linux·Mac·Android 빌드 차이가 없다 [추정].
- 화면을 SVG 로 그리면 Design → SVG 가 1:1(경로·변환 행렬·preserveAspectRatio)이고, PDF 그리기 목록과 같은 모델이다. React 로 그리고 jsdom 에서 구조를 테스트할 수 있다.

## 검토한 대안

| 대안 | 얻는 것 | 잃는 것 | 판정 |
|---|---|---|---|
| A. 웹뷰 렌더를 출력에도(DOM/CSS 줄바꿈, PNG = canvas/foreignObject 래스터, PDF = WebView2 PrintToPdf 등) | 화면 구현이 가장 빠름, CSS `keep-all` 그대로, PDF 텍스트·폰트 임베드를 브라우저가 해 줌 | OS 마다 PDF 출력 API 가 달라 `platform` 에 4벌(V5), 엔진마다 줄바꿈이 달라 Linux 확인이 Windows 를 보증 못 함, 큰 해상도는 canvas 한계·메모리, 윤곽선 변환은 JS 로 따로, 출력에 창이 필요해 S9 일괄이 화면에 묶임 | 기각 — 되돌릴 이유가 생기면(하니스에서 R1 진행폭 차이가 해결 불가) 차선 |
| B. Rust 가 화면 픽셀까지 그림(편집기는 PNG 를 받아 표시 + 핸들 오버레이) | 화면·출력 픽셀 동일 | 드래그·입력마다 래스터+이미지 전송으로 느림, 확대마다 다시 그림, 구현량 최대 | 기각 |
| C. 레이아웃을 TS 에서(브라우저 측정) 하고 줄 결과를 Rust 출력에 넘김 | 화면 쪽은 단순 | 출력이 화면 계산에 묶임(S9·F5 미리보기 불가), 정렬 폭은 Rust 가 다시 재야 해 미세 어긋남, OS 별 측정 차이 | 기각 |
| D. 출력 경로로 Rust 가 SVG 문자열을 만들고 resvg(PNG)·svg2pdf(PDF) 로 변환 | 중간 표현 하나, 코드 적음 | usvg 가 텍스트를 다시 셰이핑(두 번째 레이아웃 엔진), 윤곽선·서브셋 제어가 간접 | 보류 — R1 `scene` 구현이 과하면 단계 6 에서 재검토 |

## 결과

- 영향 모듈: `crates/render`(신규, 단계 2 에 font_info 만) · `fonts`(render::font_info 사용, 폰트 메모리 캐시) · `export`(render 사용, 파일명·타일·쓰기만) · `storage`(popasset 해석) · `boot`(스킴 등록) · 화면 `canvas`(신규, 단계 4) · `features/editor`·`generate`·`projects`(DesignView 사용).
- 의존 추가(baseline D3 표 갱신 필요): `fonts → render`, `export → render`, `presets → render`(svg_clean), `assets → render`, render → core. 화면 D2 에 `features → canvas → domain`.
- 가로 의존 후보(단계 4 에 D3 절 추가 필요): `jobs → fonts`(AI 결과 정규화 때 폰트 목록, design-format F5 의 fontCatalog). 대안 = 명령 경계(boot)에서 목록을 인자로 넘김 — 단계 4 발주 전 결정.
- 크레이트 의존(예정): rustybuzz·ttf-parser(또는 skrifa)·unicode-linebreak·unicode-segmentation·tiny-skia·resvg·krilla(+krilla-svg)·png·JPEG 인코더. 모두 [추정] — 단계 2·6 하니스에서 버전·라이선스(MIT/Apache) 확인.
- 확인 방법(빌드 없이): 구현 발주에서 **Linux 단위 테스트 + 작은 하니스**로 — ① 한글 keep-all·긴 어절·`\n`·대체 폰트 줄바꿈 골든 테스트 ② 같은 레이아웃으로 PNG 1장·PDF 1장 생성, PDF 텍스트 추출로 문구 확인 ③ (선택) Linux 의 Chromium 헤드리스로 SVG `<text>` 폭을 재 Rust 폭과 비교(WebView2 와 같은 Blink 엔진 대리). Windows WebView2 실제 확인은 단계 7 직전 CI 스모크 때.
- T9.8 판정 방법 제안: 편집기 SVG 의 줄 문자열 목록 == 출력에 쓴 레이아웃의 줄 목록(같은 함수 결과 비교) + PNG 는 하니스 이미지 비교.

## 로드맵 영향 (확정 — design-format.md 포함)

- 단계 2: "F11·F3 + core 분리"에 더해 ts-rs 생성·`limits.json`·`render` 크레이트 뼈대(font_info)·내장 폰트 파일·`popasset` 스킴(F3 로고 미리보기)을 넣는다. 끝에 **렌더 스파이크 1건**(2026-12-04 사용자 승인, layout 줄바꿈 골든 + PNG 1장 + PDF 1장, Linux 테스트)을 둬서 R1 이 막히는지 단계 4 전에 안다.
- 단계 4: 첫 발주로 `render::layout`·`fonts_layout` 명령·화면 `canvas`(DesignView 읽기 전용)를 둔다 — F5 카드·F10 썸네일이 이것을 쓴다. 로드맵 단계 5 의 렌더 방식 선행은 이 문서 확정으로 해소.
- 단계 5: F8 은 DesignView 위 편집 상호작용(선택·드래그·속성 패널)과 h 자동 확장만.
- 단계 6: F9 = `render::raster`·`render::pdf` + `export`(Exporter 4종·타일·파일명).
