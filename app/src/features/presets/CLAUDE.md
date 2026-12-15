# app/src/features/presets — 프리셋 관리 화면 (F3) + 폰트 목록 (F11)
역할: 프리셋 목록·편집 폼·브랜드 킷·미리보기와 폰트 목록·업로드 화면이 바뀔 때 수정된다
설계: 명세 F3·F11·F14 · docs/design/baseline.md D2 · docs/design/ui.md · 목업 prototype/presets.html(참고만, 요소 id 는 data-testid 로)

공개 진입점: `index.ts` → `PresetsScreen`(shell/screens.ts 등록). 다른 화면이 쓸 부품은 생길 때 index.ts 로만

의존
- 허용: `ipc`(presets·fonts·assetUrl), `ui`(format·formatError·getLanguage·부품), `domain`(Preset·limits)
- 금지: `@tauri-apps/*` 직접, 다른 feature 내부 파일, `shell`, `prototype/`

| 파일 | 역할 |
|---|---|
| PresetsScreen.tsx | 화면 배치·`usePresets`(목록·선택(첫 항목 자동)·busy/saving 잠금, 목록 ↔ 폼 서로 막음)·복제는 그 시점 `getLanguage()` 를 넘김(백엔드가 ` 복사본`/` copy` 접미사) |
| PresetList.tsx | #items 두 줄 목록·새 프리셋 · `PresetActions`(폼 아래 줄의 복제·인라인 삭제 확인) |
| PresetForm.tsx · FormFields.tsx | 탭 4개(감춘 탭도 마운트 유지, 오류 탭 표시, 저장 오류면 그 칸의 탭을 엶)·300ms 디바운스 validate(요청 순번)·저장·경고 W_*. 파일명 예시는 백엔드 `fileNameExample` 의 토큰 `{p}` 를 그릴 때 `L_PRESET_EXAMPLE_PROJECT`(ko `봄세일`·en `SpringSale`)로 바꿈 — 백엔드 `EXAMPLE_PROJECT` 와 같은 값 |
| presetDraft.ts | 기본값(F3)·초안 ↔ Preset·즉시 검사·field → L_FIELD_* 라벨·`errorText`·`previewOf` |
| BrandKit.tsx · FontField.tsx | 로고(업로드·img 미리보기)·색·필수 문구 / 제목·본문 폰트 선택(없는 폰트 "(없음)" 유지) |
| useFonts.ts · FontList.tsx | 폰트 목록 한 벌(순번)·#fontList(출처·FontFace 미리보기 `popfont ` 접두)·#fontUpload(덮어쓰기 확인·라이선스 안내)·업로드 폰트 삭제 |
| Preview.tsx | 비율·분할선(나머지는 마지막 열·행)·안전 여백·로고 위치 SVG, 외부 리소스 없음 |

규칙
- 즉시 검사는 domain limits, 저장 전 `presets.validate` 결과를 그대로 표시(백엔드가 최종). 즉시 검사 오류 중엔 validate·저장 안 함
- 오류 문구는 `errorText` 한 곳(formatError + 칸 라벨 + `hint` 키 문구). 문구·라벨은 카탈로그 키(하드코딩 금지)
- 경고 W_* 는 저장을 막지 않는다. 비동기는 연속 클릭 가드 + 오래된 응답 무시, 확인은 인라인(브라우저 confirm 금지)
- 로고·폰트는 `assetUrl` 로만(파일 경로 금지), SVG 는 `<img>` 로만. 업로드 폰트는 출처(업로드)를 항상 함께 보인다

테스트: `npm test -- features/presets` — ipc 모의(fonts.list 포함), 목업 id 기반 data-testid · 파일명 예시 ko·en(T14.5)·복제 language(T14.10) · `FontList.test.tsx` 의 FontFace 실패 시험은 전체 실행 때 가끔 실패(원인 미조사)
