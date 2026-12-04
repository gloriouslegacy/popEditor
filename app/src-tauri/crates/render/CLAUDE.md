# app/src-tauri/crates/render — 레이아웃·그리기 (popeditor-render)
역할: 줄바꿈·글꼴 대체·그리기 목록·PNG/JPG 래스터·PDF 생성 방식이 바뀔 때 수정된다
설계: docs/design/render.md(R1~R5) · docs/design/design-format.md
공개 진입점: `font_info(bytes)` · `svg_clean(bytes)` · `layout(&TextInput, &FontSet) -> Result<TextLayout, LayoutError>`(요소 하나, serde camelCase) · 이후 `scene` · `raster` · `pdf`(단계 4~6)

의존
- 들어오는 것: app 크레이트 fonts·presets·assets(svg_clean)·export (+ 명령 `fonts_layout`, 단계 4)
- 나가는 것: popeditor-core, ttf-parser·roxmltree·rustybuzz·unicode-linebreak·unicode-segmentation·serde · dev 전용 usvg·tiny-skia·krilla(기본 기능 끔)·pdf-extract·serde_json
- 금지: tauri·std::fs·시스템 폰트 조회·시계 (src/ 한정, tests/ 는 골든·시간 측정에 사용 가능)

| 파일 | 역할 |
|---|---|
| font_info.rs | 패밀리·굵기·기울임·fsType(0x0002·0x0100·0x0200·해석 불가 → 윤곽선) 파싱 |
| svg_clean.rs · svg_css.rs · svg_limits.rs | 업로드 SVG 정리(허용 목록)·CSS 허용 목록·파서 방어(사전 스캔·use 증폭·data 이미지 상한) |
| layout.rs · layout_chars.rs | R2 줄 나눔(한글 → U+0800 AL 치환으로 keep-all, 긴 어절 grapheme, `\n`, 줄 끝 스페이스·탭 제외)·대체 런·half-leading / 문자 분류 |
| scene.rs · raster.rs · pdf.rs | (단계 4~6) 그리기 목록·tiny-skia·krilla — 스파이크 tests/spike_output.rs 가 방식 실증 |

규칙
- 입력은 바이트·구조체만(파일 경로 금지). 내장 폰트 `app/src-tauri/resources/fonts/`(Pretendard v1.3.9·Noto Sans KR Sans2.004, OFL 동봉, 앱 크레이트가 `include_bytes!`)
- 폰트 대체 순서: 요소 폰트 → Pretendard(같은 거리면 가벼운 굵기) → Noto Sans KR → .notdef, OS 폰트 금지. 화면은 런의 실제 굵기를 그대로 써야 한다(CSS 매칭과 다름)
- 정리된 SVG 는 화면에서 `<img>` 로만 표시(인라인 금지). 엔티티 선언 SVG 는 거부(사용자 확정). 애매한 입력은 거부 쪽
- SvgError·FontError·LayoutError 는 앱 명령 경계에서 E_ 코드로 매핑
- 줄바꿈 규칙(render.md R2)을 바꾸면 저장된 시안의 모양이 바뀐다 — ADR 새 절 먼저, 골든은 `UPDATE_GOLDEN=1` 로만 갱신. 새 크레이트는 라이선스 확인

테스트: `cargo test -p popeditor-render` — 공격 입력·셰이핑 1초 상한, 줄바꿈 골든(app/shared/fixtures/layout), PNG·PDF 스파이크(`SPIKE_OUT=<dir>` 로 결과 저장)
