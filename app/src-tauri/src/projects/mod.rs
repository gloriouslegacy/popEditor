// projects: 프로젝트 저장·열기(명세 F10, s4 §6). 지금은 저장소 계층(store)만 있다.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "명령·boot manage 가 붙기 전의 저장소 계층(ProjectStore)"
    )
)]

mod store;
