// skills: 스킬(F15) 저장·가져오기·내보내기·요청에 넣을 스킬 고르기(s56-structure §1).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장소·목록(F15)이 부른다")
)]
mod builtin;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기(F15)가 부른다")
)]
mod frontmatter;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 링크 가져오기 명령(F15)이 부른다")
)]
mod link;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기 명령(F15)이 부른다")
)]
mod rules;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 관리 명령·boot 상태(F15)가 부른다")
)]
mod store;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills zip 가져오기·내보내기 명령(F15)이 부른다")
)]
mod zip_io;
