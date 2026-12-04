# app/src-tauri/crates/render — 레이아웃·그리기 (popeditor-render)
역할: 줄바꿈·글꼴 대체·그리기 목록·PNG/JPG 래스터·PDF 생성 방식이 바뀔 때 수정된다
설계: docs/design/render.md(R1~R5) · docs/design/design-format.md
공개 진입점: `font_info(bytes)`·`svg_clean(bytes)`(단계 2) · `layout(texts, fonts)` · `scene(design, layouts, images)` · `raster::render_rows`/`render_tile` · `pdf::write`(단계 4~6 에 추가)

의존
- 들어오는 것: app 크레이트 fonts·presets·assets(svg_clean)·export (+ 명령 `fonts_layout`)
- 나가는 것: popeditor-core, ttf-parser·roxmltree(일반), usvg(테스트 전용) · 이후 셰이핑·래스터·PDF 크레이트
- 금지: tauri·std::fs·시스템 폰트 조회·시계

| 파일 | 역할 |
|---|---|
| font_info.rs | 패밀리·굵기·기울임·fsType(0x0002·0x0100·0x0200·해석 불가 → 윤곽선) 파싱 |
| svg_clean.rs | 업로드 SVG 정리(허용 목록 요소·속성, `<a>` 링크 제거, 출력 20MiB) — presets·assets 공용 |
| svg_css.rs | CSS 선언 허용 목록·선형 `url(#id)` 검사·`<style>` 1MiB 상한 |
| svg_limits.rs | 파서 방어: 사전 스캔(태그·속성 256·깊이 256·xmlns 64·DOCTYPE 서브셋 거부), use 증폭·중복 id·이중/`%` href, data 이미지 개수·픽셀 |
| layout.rs · scene.rs · raster.rs · pdf.rs | (단계 4~6) 줄 나눔·그리기 목록·tiny-skia·krilla |

규칙
- 입력은 바이트·구조체만(파일 경로 금지). 내장 폰트 `app/src-tauri/resources/fonts/`(Pretendard v1.3.9·Noto Sans KR Sans2.004, OFL 동봉, 앱 크레이트가 `include_bytes!`)
- 폰트 대체 순서: 요소 폰트 → Pretendard → Noto Sans KR → .notdef, OS 폰트 금지
- 정리된 SVG 는 화면에서 `<img>` 로만 표시(인라인 금지). 엔티티 선언 SVG 는 거부(사용자 확정). 애매한 입력은 거부 쪽
- SvgError·FontError 는 앱에서 E_FILE_SIZE(TooLarge)·E_FILE_BROKEN(나머지)로 매핑
- 줄바꿈 규칙(render.md R2)을 바꾸면 저장된 시안의 모양이 바뀐다 — ADR 새 절 먼저. 새 크레이트는 라이선스 확인

테스트: `cargo test -p popeditor-render` — 공격 입력은 1초 상한 시간 테스트, 이후 줄바꿈 골든·PNG/PDF 하니스
