//! layout 의 문자 분류(render.md R2).

/// 줄 끝에서 폭에 안 세는 문자: CSS 처럼 스페이스·탭과 줄바꿈 문자만(NBSP·전각 공백은 폭에 남김).
pub(crate) const LINE_END_TRIM: [char; 9] = [
    ' ', '\t', '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
];

/// 폰트 선택에서 보지 않는 문자(제어·폭 없는 공백·이음·방향 제어·이체 선택자·BOM·soft hyphen).
pub(crate) fn ignorable(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{2060}' | '\u{FEFF}' | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}' | '\u{FE00}'..='\u{FE0F}')
}

pub(crate) fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}'
        | '\u{AC00}'..='\u{D7A3}' | '\u{D7B0}'..='\u{D7FF}')
}
