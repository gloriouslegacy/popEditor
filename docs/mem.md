# 세션 메모 (갱신 2026-12-09 · 커밋 git log -1 기준, H15 커밋 99c0c4d 는 로컬)
## 끝낸 것 (최근)
- 새 디자인(docs/design/ui.md, prototype/ 6장 사용자 승인) 앱 적용: 토큰·Icon·왼쪽 메뉴·상태줄 배지·프리셋·AI 설정 창·홈·빈 편집·출력 화면(T1.10, H25 navigate)
- Linux N1~N5 · 오류 코드 E_PROVIDER_UNUSABLE·E_KEY_READ·E_KEY_UNLOCK
- 단계 4: H4 · H5(+로고 자리 미리보기 크기) · H12(기본 10종 초안) · H14(요청 문서) 검토 끝·푸시
- 사용자 결정(로고 자리 크기·남는 사진·필수 문구 위치 = 안전 영역 맨 아래·키 삭제 확인)은 명세에 있음
## 진행 중
- H15 생성 흐름(99c0c4d, lib 289 통과) — reviewer + security-reviewer 검토 중. `높음` 없으면 푸시
## 다음에
- H16(명령·Channel·lib.rs 등록) 전에 generate.rs 348줄이라 분할 먼저 · run.rs `run finished` ERROR → DEBUG · select.rs t6_6 에 KeyRead · mod.rs Cause 낡은 shortcut 주석 · 로그에 exit·작업 ID([j=]) 연결 · jobs/CLAUDE.md 로그 형식 갱신
- H15 shortcut(메인 판단 대기): PromptTooLarge → E_RANGE(field=request) · auto+authOverride → E_REQUIRED(field=provider) · 시안 수 1..=4 상수(limits.json 키 없음)
- 이후 H18 → H10·H11(PDF/.ai 첨부 전달) → H19·H20 → H21~H24·H26~H32 → H33(기본 10종 사용자 승인)·H34
- 홈 최근 프로젝트(F10 화면과 함께) · `이 프리셋으로 시안 만들기` 는 H26 때 · app/src-tauri/CLAUDE.md 에 templates_*·TemplateStore · 단계 7 직전 N6~N8, Windows 창 생성 시점(N4)
## 열린 것
- [모름] libfuse2 없는 Ubuntu 24.04 의 AppImage · KWallet 잠긴 채 검색 · Claude 무료 계정 subscriptionType(단계 7) · 실제 창에서 새 화면 · codex 에 SVG 첨부 · Windows .cmd argv
- 줄 수: error.rs 350(다음 코드 전 테스트 분리)·settings/commands.rs 350·presets/store 488·fonts/store 496·ai/status 463·smoke 471 · gate-auditor log 점검 미실행
