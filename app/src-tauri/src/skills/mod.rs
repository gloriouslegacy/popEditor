// skills: 스킬(F15) 저장·가져오기·내보내기·요청에 넣을 스킬 고르기(s56-structure §1).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기(F15)가 부른다")
)]
mod frontmatter;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "skills 저장·가져오기 명령(F15)이 부른다")
)]
mod rules;
