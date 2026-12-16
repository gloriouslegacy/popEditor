# 세션 메모 (갱신 2026-12-16 · 단계 6 F9 진행 중 · render·export 뼈대 커밋)
## 끝낸 것 (단계 6, 모두 푸시)
- 구조·사전 확인 docs/nav-drafts/s6-structure.md·s6-precheck.md · F9 결정 줄(충돌 번호 묶음·폴더 되돌림·실제 크기 잘림·래스터 인쇄·SVG 글자 앱 내장 폰트 + 내보낼 때 W_SVG_TEXT_FONT 경고 — 2026-12-16 사용자 확정)
- 백엔드: M1 오류·문구(af332a9) · B1 · B8 lastDir(8dca58f) · B2 open_folder·check_output_path(2e2e235) · B7 write_new(8dcb089) · B3 파일 이름·export_names(3bae982) · B9 read·layout_bundle(404a4dc) · B10 export 뼈대 prepare·pick_folder·open_folder·is_local_absolute(2bc1504)
- render: B4 scene(d3c331f)·scene_types 분리(1b2eb7c) · B5a image_src(fbb9b10) · B5c SVG 글자 폰트·글자 예산(d08508a) · B5b-1 raster·glyph·필터 상한(762e0b8)
- 화면: H1 ipc exporter(48169fd) · H3 FormatPicker·OutputFields·exportRules·WarnConfirm(cefa29d)
## 다음 (s6-structure §9 순서)
- B5b-2 encode(진행 중) → B6 pdf·pdf_text(krilla, 이때 resvg raster-images 로 SVG 안 PNG·JPG 켤지 라이선스 확인) → B11 export_run → B12 인쇄 백엔드 → H2 ExportScreen·useExport → H4 shell·편집기 출력 버튼 → H5 인쇄 UI → D1 문서 → 단계 끝 점검
- B11 에 넣을 것: Raster::new max_side·폰트 합계 상한(fontsTotalMaxBytes)·W_SVG_TEXT_FONT 경고·decode 에 내장 폰트 넘기기·기본 폴더 만들기·`read::asset` expect 제거·OutputFormat 확장자 두 벌 합치기·error_tests 키 목록에 W_SVG_TEXT_FONT
- 안내 파일 갱신(단계 끝에 묶어서): src-tauri 루트(export 명령·platform is_local_absolute·write_new)·settings·projects·fonts·render(image_src·raster·glyph·svg_limits_tests·usvg 본 의존)·core(export_names·NameTooLong)·ipc(exporter)·features/export(새)
## 열린 것
- 사용자 확인(실측): codex 작업 폴더 밖 읽기 · xdg-portal 대화상자 · 팝업·메뉴 위치 · 실제 깃허브 API · 128KiB 스킬 · 라이트 그림자 · Claude 사용량 · 클립보드 · English 최소 창 · 웹뷰 날짜 · Windows 치명 대화상자·Windows 경로 시험(cfg windows)·실제 프린터(단계 7)
- 부채: raster.rs 350 꽉 참 · svg_clean.rs 467 · limits.rs 345 · TempDir 시험 도우미 4벌 · blocking 도우미 3벌 · K2 남은 원문 field(projects·presets·jobs)
- 스크래치 target 3.9G(/tmp) — 단계 6 끝나면 사용자에게 삭제 요청
- 주의: 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · vitest 는 `app/` 에서 · 동시 발주 땐 바꾼 파일만 rustfmt · 진행 로그 시각은 `date` 실측(어림값 STALL 오탐)
