# app/src/features/presets — 프리셋 관리 화면 (F3) + 폰트 목록 (F11)
역할: 프리셋 목록·편집 폼·브랜드 킷·미리보기와 폰트 목록·업로드 화면이 바뀔 때 수정된다
설계: 명세 F3·F11 · docs/design/baseline.md D2 · 목업 prototype/presets.html(참고만, 요소 id 는 data-testid 로)

공개 진입점: `index.ts` → `PresetsScreen`(shell/screens.ts 등록). 다른 화면이 쓸 부품은 생길 때 index.ts 로만

의존
- 허용: `ipc`(presets·fonts), `ui`(format·formatError·부품), `domain`(Preset·limits)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, `shell`, `prototype/`

| 파일(예정) | 역할 |
|---|---|
| PresetsScreen.tsx | 화면 배치·선택 상태(목록 ↔ 폼) |
| PresetList.tsx | #items 목록(이름·해상도·방향)·추가·복제·삭제 |
| PresetForm.tsx · fields/* | 편집 폼·즉시 검증·저장·파일명 예시·경고 (E9b) |
| BrandKit.tsx · Preview.tsx | 로고·색·폰트·필수 문구 / 비율·분할선·여백·로고 위치 미리보기 (E9c) |
| FontList.tsx | #fontList·#fontUpload, 출처(내장/업로드) 표시·덮어쓰기 확인·삭제·라이선스 안내 (E9d) |

규칙
- 즉시 검증은 domain limits 로 하고 저장 전 `presets.validate` 결과를 그대로 표시(백엔드가 최종)
- 오류는 `formatError`, 칸 이름은 params.field(JSON 경로) → 한글 라벨 매핑을 이 폴더 한 곳에서. `hint` param 이 있으면 그 키 문구를 덧붙인다(I_SVG_RESAVE)
- 경고 W_* 는 저장을 막지 않고 폼 아래 표시. 문구·라벨은 messages.ko.json 키(하드코딩 금지)
- 로고·폰트 미리보기는 `popasset://<영역>/<키>` URL 만(파일 경로 금지), SVG 는 `<img>` 로만
- 업로드 폰트는 이름 옆에 출처(업로드)를 항상 함께 보인다(내장 이름 혼동 방지)

테스트: `npm test -- features/presets` — ipc 모의, 목업 id 기반 data-testid
