# 세션 메모 (갱신 2026-12-16 · 단계 6 F9 완료 · 다음 단계 7)
## 끝낸 것 (모두 푸시)
- 단계 6 F9 출력 완료: 백엔드 export(prepare·pick_folder·open_folder·run·print_image, RUN_TURN 직렬화, 로그 for_log_code) · render(scene·image_src·raster·encode·pdf) · 화면 features/export(ExportScreen·인쇄) · shell 등록·편집기 출력 버튼(useAutosave saveNow)
- 끝 점검 docs/nav-drafts/s6-review.md(높음 0) · 로컬 검사 화면 1878·Rust 1391 통과 · 안내 파일 12개 갱신(export 2개 새로) · 설계 문서 정정(D1·D2)
- 메인 결정(2026-12-16): 확인창 경고 = 카드 배지 3종 · toast 대신 결과 상태 줄 · 번호 소진 E_SAVE · R4 측정 로그는 문서만 구현에 맞춤 · 인쇄 그림 간선(assets·DataDir)은 부채 · 인쇄 배율 0.9375 모든 OS(Windows 다르면 print_image 가 배율 반환) · storage·platform 안내 파일 안 만듦
## 사용자 확인 대기
- docs/guides/s6-real-check.md (실제 앱 출력·인쇄·.ai 열기) · docs/guides/p30-real-check.md 남은 것
- 스크래치 target 3.9G(/tmp/claude-1000/s/195640782678/scratchpad) 삭제 여부
## 다음
- 단계 7 (docs/roadmap.md): F16 실사용자 가이드(docs/spec/guide.md) · release.yml 가이드 zip · Windows 실측(인쇄 배율·경로 한도·폴더 열기·대화상자) · tauri build·CI 수동 1~2회 · v0.1.0 태그는 사용자 승인 뒤
## 부채 (트리거 때)
- 350 가득: render raster.rs 349(→raster_image.rs)·pdf.rs 344(→pdf_image.rs)·export run.rs 340(→names.rs) · fonts store.rs 492(전체) · svg_clean.rs 467 · limits.rs 359
- 중복: PDF 최소 DPI 식 4곳 · 형식→확장자 2벌 · 대체 폰트 판정 2곳 · formatBytes 2곳 · TempDir 시험 도우미 4벌 · blocking 도우미 3벌 · tests/spike_output.rs 겹침 후보
- export → assets·boot DataDir 간선(TmpAssets 메서드로 옮기면 없어짐) · 폰트 합계 상한 없음 · 이미지 전체 디코드(합계 2억 픽셀로 막음)
## 주의
- 커밋 전 외부 앱 이름 0건 · `app/.vitest/` 커밋 금지 · vitest 는 `app/` 에서 · 동시 발주 땐 바꾼 파일만 rustfmt · 진행 로그 시각은 `date` 실측 · 감시 FAIL 이 "0 failed" 에 오탐
