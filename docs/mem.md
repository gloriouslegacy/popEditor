# 세션 메모 (갱신 2026-12-09 · origin 푸시 완료, 작업 트리 깨끗)
## 끝낸 것 (최근)
- 단계 4 화면 전부 검토·푸시: H26~H32 · T10.7 홈 최근 프로젝트 · ipc 테스트 분할
- 제공자별 모델·추론 강도(F2·F5·F6, 2026-12-09 사용자 확정) 백엔드·설정 창·생성 폼 모두 검토·푸시. 요청 choice `{provider, model, effort}`, 실행 대상이 표시와 다르면 그 제공자 설정값
- H34 60초: 첫 측정 123초(effort high 물려받음) → 기본 낮음으로 재측정 중앙값 40.1초 통과, 15/15. 품질 사용자 "낮음 유지". 기록 docs/design/ai-cli.md 끝 절. 시안 그림 /tmp/claude-1000/s/808316242856/scratchpad/bench_low/sheet.png
- 이미지 첨부 시 모든 시안에 사진(F5·T5.13, 사용자 확정): 사진 자리 템플릿만 배정(내장은 방향별 2종)·프롬프트 지시·자리 없는 템플릿 conform 사본 보정. 검토·보안 통과, 푸시
## 다음
- H33 기본 10종 사용자 승인(`app/` 에서 npm run tauri dev) → 단계 4 F 상태(F4·F5·F6·F10)·로드맵 갱신
- [선택] 실제 CLI 로 T5.13 "시안마다 사진" 실측(사용량 듦, 사용자 승인 필요)
- 정리 후보: Modal·useLayoutDeps·toError·when 복사본 공용화 · limit() 6곳 · `.vh` 두 벌 · 프로젝트 썸네일 회색 · PDF 참고만 카드 알림 · 오류 조사 "은(는)" · 자동 저장 늦은 응답(F8 때) · ProviderRow.tsx:162·ipc/settings.ts:56 공백 깨짐 · 겹침 경고 없음(장식이 제목 가림) · `Assignment.reused` 테스트에서만 씀 · is_photo 가 이름 확장자 의존 · 생성 폼 "이번 요청만" 안내 문구 없음
- 단계 7 전: pdfium 출처 · Windows(자식 프로세스·.cmd·WebView2 CSP·popasset·끌어 놓기·CLI --effort) · codex·agy 모델·강도 플래그 실측 · AppImage 2GiB · smoke.sh
## 열린 것
- [모름] 실제 Tauri 웹뷰 끌어 놓기·popasset 이미지 · libfuse2 · KWallet · hayro 품질 · haiku 가 xhigh/max 받는지
- 줄 수 상한 닿음: error.rs·settings/commands.rs·projects/commands.rs·jobs/commands.rs 344 · generate_tests 500·fonts/store 492·ai/status.rs 463
