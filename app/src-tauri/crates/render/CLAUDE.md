# app/src-tauri/crates/render — 레이아웃·그리기 (popeditor-render)
역할: 줄바꿈·글꼴 대체·그릴 항목 목록(scene)·PNG/JPG 래스터·PDF 생성 방식, 출력 이미지 읽기, AI 첨부 사본 축소 규칙, PC 폰트 헤더 읽기·TTC 떼어 내기가 바뀔 때 수정된다
설계: docs/design/render.md(R1~R5) · docs/design/design-format.md · docs/design/connect.md V-8(image_fit) · docs/nav-drafts/s6-structure.md §2-3·§6·§7 · s6-precheck.md P0b(크레이트 판·라이선스·띠 메모리) · docs/nav-drafts/s8-structure.md §4(PC 폰트 F20) · docs/spec/v020.md F20
공개 진입점: `font_info(bytes)` · `font_scan::scan_faces(len, max_faces, read_range: FnMut(u64, usize) -> Option<Vec<u8>>) -> Vec<Result<FaceSummary, Broken>>`(`Skip` 포함, F20) · `ttc_face::extract(bytes, index) -> Result<Vec<u8>, TtcError>`(F20, TTC face 하나 → 독립 sfnt, TTF/OTF 는 index 0 이면 그대로) · `svg_clean(bytes)` · `layout(&TextInput, &FontSet) -> Result<TextLayout, LayoutError>`(요소 하나, serde camelCase) · `image_fit(bytes, kind, max_edge, max_pixels)` · 출력(단계 6): `scene::build(&Design, &layouts) -> Scene` → `raster::Raster::new(scene, fonts, images, w, h, max)`·`region(Region)` → `encode::{png(raster, region, dpi, out), jpg(raster, region, dpi, quality, out)}`(`impl Write`) / `pdf::write(scene, fonts, images, size, dpi, max_mm) -> Pdf{bytes, outlined}` · `image_src::decode(bytes, kind, max_pixels, svg_fonts)` · `PathSeg`
의존
- 들어오는 것: app 크레이트 fonts(font_info·layout·font_scan·ttc_face)·presets(svg_clean)·assets(svg_clean)·export(scene·raster·encode·pdf·image_src) · ai/http(image_fit)
- 나가는 것: popeditor-core·ttf-parser·roxmltree·rustybuzz·unicode-linebreak·unicode-segmentation·serde·png·zune-jpeg·jpeg-encoder(기본 기능 끔)·svgtypes·usvg/resvg 0.47(기본 기능 끔)·tiny-skia 0.12(BSD-3)·krilla 0.8.2(기본 기능 끔)·krilla-svg — 판은 `=` 고정, 올릴 때 라이선스·MSRV 1.92 확인(P0b 꼴) · dev: serde_json·pdf-extract
- 금지: tauri·std::fs·시스템 폰트 조회·시계 (src/ 한정, tests/ 는 골든·시간 측정에 사용 가능)
| 파일 | 역할 |
|---|---|
| font_info.rs | 패밀리·굵기·기울임·fsType(0x0002·0x0100·0x0200·해석 불가 → 윤곽선) 파싱. 패밀리 이름 규칙 `family(Names)` 는 font_scan 과 공유 |
| font_scan.rs · font_scan_tests.rs | PC 폰트 헤더만 읽기(테이블 디렉터리·head·name·OS/2·cmap·post 앞 32B, fvar 는 꼬리표만) → face 마다 패밀리·굵기·기울임·fsType·한글(U+AC00·U+D7A3)·가변, 뺄 이유 `Skip`(bit 1·9·8·fsType 못 읽음·기울임), TTC 는 face 마다(`max_faces` 까지), 테이블당 4MiB 넘음·범위 밖·짧은 읽기 → `Broken`. hhea·maxp 는 안 봄(복사 때 font_info 가 다시 거름). `be32` 는 ttc_face 와 공유 |
| ttc_face.rs · ttc_face_tests.rs | TTC 에서 face 하나를 떼어 새 sfnt 로 다시 배치(그 face 디렉터리의 테이블만, 공유 테이블 복사, 4B 정렬, head 체크섬 조정 다시 계산), 범위 밖·겹침·테이블 0개·출력 > 입력 → `TtcError`(앱 경계에서 E_FILE_BROKEN). 테이블 4096개 이상이면 searchRange 값만 틀림(읽는 쪽이 안 씀, 낮음) |
| svg_clean.rs · svg_css.rs · svg_limits.rs(+_tests) | 업로드 SVG 정리(허용 목록)·CSS 허용 목록·파서 방어(사전 스캔·use 증폭·data 이미지 상한·필터 상한·글자 예산). svg_clean.rs 전체 467줄 — 고칠 때 시험 분리 |
| layout.rs · layout_chars.rs | R2 줄 나눔(한글 → U+0800 AL 치환으로 keep-all, 긴 어절 grapheme, `\n`, 줄 끝 스페이스·탭 제외)·대체 런·half-leading / 문자 분류. 343줄 |
| image_fit.rs · exif.rs | AI 첨부 사본 축소(헤더로 픽셀 상한 먼저·박스 필터·같은 형식으로) / JPEG EXIF 방향·메타데이터 판정(목록 밖은 모두 메타데이터) |
| scene.rs · scene_types.rs · path_d.rs | 시안 + 레이아웃 → 그릴 항목(요소 행렬·fit 사각형·글리프 위치, 캔버스 px). 수식은 화면 canvas/svg.ts 와 같다 — 한쪽을 바꾸면 둘 다 / 타입 / path `d` → 절대 선분(svgtypes, 호 → 3차 곡선, 오류면 거부) |
| image_src.rs | 출력 이미지 원본: PNG·JPEG 헤더 픽셀 상한 → RGBA(EXIF 방향), SVG 는 다시 svg_clean → usvg(외부 href 막음·data 는 PNG·JPEG 만·글자는 넘겨받은 내장 폰트만) |
| glyph.rs | 글리프·도형 윤곽 → 경로(raster 와 PDF 윤곽선 대체가 함께 씀) |
| raster.rs · encode.rs | 그릴 항목 → tiny-skia, 맨 위부터 같은 가로 띠(256행)로 그리고 영역만 잘라 냄 / 영역 → PNG(sRGB·pHYs)·JPG, 띠씩 그려 바로 쓰고 버림. raster.rs 349줄 — 더하기 전에 이미지 준비를 `raster_image.rs` 로 |
| pdf.rs · pdf_text.rs | 페이지 = px × 72/DPI pt, 긴 변 > `max_mm` 이면 PageTooLarge, 도형 벡터·이미지 원본·SVG 벡터 / 포함 가능 폰트는 서브셋 + ToUnicode, 포함 금지는 glyph 윤곽(`outlined` 로 보고). pdf.rs 344줄 — 더하기 전에 이미지 준비를 `pdf_image.rs` 로 |
규칙
- 입력은 바이트·구조체만(파일 경로 금지 — PC 폰트는 호출자가 연 파일의 범위 읽기 함수만), 출력은 `impl Write`. 내장 폰트 `app/src-tauri/resources/fonts/`(Pretendard v1.3.9·Noto Sans KR Sans2.004, OFL 동봉, 앱 크레이트가 `include_bytes!`)
- 폰트 대체 순서: 요소 폰트 → Pretendard(같은 거리면 가벼운 굵기) → Noto Sans KR → .notdef, OS 폰트 금지. 화면은 런의 실제 굵기를 그대로 써야 한다
- 정리된 SVG 는 화면에서 `<img>` 로만 표시(인라인 금지). 엔티티 선언 SVG 는 거부(사용자 확정). 애매한 입력은 거부 쪽
- 수치 상한은 이 크레이트에 두지 않는다 — 호출부가 `limits::get()` 값을 넘김(image_fit·image_src `max_pixels`, raster `max`, pdf `max_mm`, font_scan `max_faces`). 예외: 파서 방어 상수(`MAX_SVG_BYTES`·font_scan 테이블당 4MiB)
- 오류(SvgError·FontError·TtcError·LayoutError·FitError·SrcError·RasterError·EncodeError·PdfError)는 앱 명령 경계에서 E_ 코드로(FitError TooManyPixels → E_FILE_SIZE, TtcError → E_FILE_BROKEN, 출력 쪽은 export `app_error`)
- 바이트를 훑는 코드는 `get`·`checked_add` 만, 패닉 경로 0. 줄바꿈 규칙(R2)을 바꾸면 저장된 시안 모양이 바뀐다 — ADR 새 절 먼저, 골든은 `UPDATE_GOLDEN=1` 로만
테스트: `cargo test -p popeditor-render` — 공격 입력·셰이핑 1초 상한, 줄바꿈 골든, image_fit(·_meta), scene(canvas 와 같은 수식)·image_src(폭탄·깨진 입력·fs 로더 없음)·raster·raster_shapes·encode(sRGB·띠 이음)·pdf·pdf_place(텍스트 추출·서브셋·윤곽선·mm), font_scan(T20.2 — fsType·기울임·가변·TTC·손상·읽기 상한), ttc_face(T20.1 TTC — font_info·layout·pdf 글자 추출, 손상·범위 밖·겹침·출력 상한), 스파이크(`SPIKE_OUT=<dir>`)
