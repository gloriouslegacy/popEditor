# 세션 메모 (갱신 2026-12-16 · 단계 7 완료 · v0.1.0 공개)
## 끝낸 것 (푸시됨)
- v0.1.0 태그(e3842ee) → release.yml 49749097442 성공: verify·build(windows·linux)·publish, 2026-12-16 08:11 UTC 공개 https://github.com/gloriouslegacy/popEditor/releases/tag/v0.1.0
- 자산 6개: setup.exe·sig, AppImage·sig, latest.json(windows-x86_64·linux-x86_64), popeditor-guide-0.1.0.zip(43파일, CLAUDE.md 0) · 피드 releases/latest/download/latest.json = 0.1.0
- 가이드 F16 완료: 웹 https://gloriouslegacy.github.io/popEditor/guide/ (en …/guide/en/), 사용자 확인 뒤 요청 반영 — ② 첫 문장 강조 상자(ad9cd86)·⑨ 문제/해결 카드(e3842ee)
- 단계 7 전체: B1~B7 · A1~A7·A6a·A6b · G1 · D1·D2 · W1(Windows 시험 멈춤) · CI 4회 + 릴리스 1회
## 열린 것 (v0.1.0 다음)
- cdp.mjs `send` 시간 제한 없음(Chrome 무응답 때 guide 검사 멈춤) · guide:browser 외부 요청은 기록만
- updater `requireSignedVersion`(U7, 다음 릴리스) · T1.6(업데이트 실설치)은 다음 릴리스에서
- 실사용자 몫: 실제 앱 출력·인쇄·.ai 열기, AI CLI 3종 실측(로드맵 머리 줄)
- store.rs 349/350줄(고치려면 분할 먼저)
## 사용자 할 일
- /tmp/guide-chrome-THFtpf 빈 폴더 1개(지워도 됨)
## 주의
- 커밋 전 외부 앱 이름 0건(docs/local/guide-names.txt) · app/.vitest/ 커밋 금지 · 다음 릴리스도 태그는 사용자 승인
