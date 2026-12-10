# 발주 교훈
- 2026-12-10 p8b conflict: 새 오류 원인 추가를 맡기며 "jobs 건드리지 않음" 을 적음 → ai::run `Cause`·`RunErrorKind` 에 칸을 더하는 발주는 jobs/mod.rs `from_run`(빠짐없는 match)과 RunError 를 직접 만드는 jobs 테스트 수정을 Files 에 미리 허용한다
- 2026-12-10 메인이 P6b 끝 보고를 "말하면 바로 시작할게"로 마치고 턴을 멈춤(run-policy `명세 확정·다음 단계 = 보고하고 계속` 위반, 사용자 지적) → 작업 단위·단계 끝마다 run-policy 를 다시 Read 하고, `보고하고 계속` 이면 보고 한 줄 + 같은 턴에 다음 발주를 띄운다. 항상 묻는 것(ref §3-8)·결정 필요일 때만 멈춘다
