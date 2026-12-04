# app/src/ipc — 백엔드 명령 경계

역할: 화면이 백엔드를 부르는 유일한 통로. Tauri `invoke`·Channel·JS 로그 플러그인을 감싸 타입 붙인 함수로 내보낸다.
설계: docs/design/baseline.md D1·D6

공개 진입점
- `index.ts` 에서 모듈별 묶음 export: `update`(check·install) · `smoke`(ready) · `app`(version) — 이후 F 마다 같은 이름의 파일 추가
- 실패는 `AppError { code, message, params }` 로 throw

규칙
- 명령 이름 = 백엔드 `<모듈>_<동사>` 그대로. 파일 1개 = 백엔드 모듈 1개
- 실패 시 명령 이름·코드를 JS 로그(`@tauri-apps/plugin-log`)로 남긴 뒤 throw — 로그는 이 폴더에서만
- API 키 원문을 받는 함수는 만들지 않는다(키는 끝 4자리만 내려옴, F2)
- 진행 스트림(F5~)은 Channel 로, 구독 해제 함수를 함께 돌려준다

의존
- 허용: `@tauri-apps/api`, `@tauri-apps/plugin-log`, `domain`
- 금지: `react`, `features`, `shell`, `ui`

테스트: `npm test -- ipc` — `@tauri-apps/api/core` 모의로 성공·실패·로그 호출 확인
