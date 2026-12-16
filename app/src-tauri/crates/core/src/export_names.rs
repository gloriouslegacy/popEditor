//! 한 번 내보내기의 파일 이름 묶음 — spec F9. I/O 없음: 있는지 확인은 호출자의 `exists` 가 한다.

use crate::filename::{check_len, render, FileNameCtx};
use crate::preset::OutputFormat;
use crate::validate::InvalidKind;

/// 충돌 번호 시도 상한. 넘으면 `TooMany`.
const MAX_N: u32 = 9999;

/// 한 번 내보내기에서 만들 파일 하나. `tile` = (행, 열), 1부터. 전체 그림이면 `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportFile {
    pub format: OutputFormat,
    pub tile: Option<(u32, u32)>,
}

impl ExportFile {
    fn name(&self, stem: &str) -> String {
        let ext = match self.format {
            OutputFormat::Png => "png",
            OutputFormat::Jpg => "jpg",
            OutputFormat::Pdf => "pdf",
            OutputFormat::Ai => "ai",
        };
        match self.tile {
            Some((row, col)) => format!("{stem}_r{row}c{col}.{ext}"),
            None => format!("{stem}.{ext}"),
        }
    }
}

/// `set` 의 파일 이름(확장자 포함, `set` 순서). 충돌 번호는 묶음 전체가 하나를 쓴다(2026-12-16 사용자 확정):
/// 번호 1부터, 묶음의 이름 중 하나라도 `exists` 면 모두 다음 번호. 규칙에 `{n}` 이 있으면 그 자리를,
/// 없으면 2번부터 이름 끝에 `_<번호>` 를 붙인다. `ctx.n` 은 쓰지 않는다.
/// 호출자 계약: `exists` 는 읽기 오류를 `true` 로 돌리지 않는다.
/// 오류는 [`render`] 와 같고, `_<번호>` 를 붙여 `fileNameMaxChars` 를 넘으면 `NameTooLong`,
/// [`MAX_N`] 번까지 모두 있으면 `TooMany`.
pub fn export_names(
    set: &[ExportFile],
    rule: &str,
    ctx: &FileNameCtx,
    mut exists: impl FnMut(&str) -> bool,
) -> Result<Vec<String>, InvalidKind> {
    let has_n = rule.contains("{n}");
    let first = render(rule, &FileNameCtx { n: 1, ..*ctx })?;
    for n in 1..=MAX_N {
        let stem = if n == 1 {
            first.clone()
        } else if has_n {
            render(rule, &FileNameCtx { n, ..*ctx })?
        } else {
            let tailed = format!("{first}_{n}");
            check_len(&tailed)?;
            tailed
        };
        let names: Vec<String> = set.iter().map(|f| f.name(&stem)).collect();
        if !names.iter().any(|name| exists(name)) {
            return Ok(names);
        }
    }
    Err(InvalidKind::TooMany)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::get as limits;
    use std::collections::HashSet;

    const PNG: ExportFile = ExportFile {
        format: OutputFormat::Png,
        tile: None,
    };
    const PDF: ExportFile = ExportFile {
        format: OutputFormat::Pdf,
        tile: None,
    };

    fn ctx() -> FileNameCtx<'static> {
        FileNameCtx {
            project: "봄세일",
            preset: "본관 1F 세로",
            date: "20261216",
            n: 7,
        }
    }

    fn names(
        set: &[ExportFile],
        rule: &str,
        existing: &[&str],
    ) -> Result<Vec<String>, InvalidKind> {
        let existing: HashSet<&str> = existing.iter().copied().collect();
        export_names(set, rule, &ctx(), |name| existing.contains(name))
    }

    #[test]
    fn t9_5_no_collision_uses_number_one() {
        assert_eq!(
            names(&[PNG, PDF], "{project}_{preset}_{n}", &[]).unwrap(),
            ["봄세일_본관 1F 세로_1.png", "봄세일_본관 1F 세로_1.pdf"]
        );
    }

    #[test]
    fn t9_5_collision_raises_n_for_the_whole_set() {
        let got = names(
            &[PNG, PDF],
            "{project}_{preset}_{n}",
            &["봄세일_본관 1F 세로_1.pdf", "봄세일_본관 1F 세로_2.png"],
        )
        .unwrap();
        assert_eq!(
            got,
            ["봄세일_본관 1F 세로_3.png", "봄세일_본관 1F 세로_3.pdf"]
        );
    }

    #[test]
    fn t9_5_rule_without_n_appends_tail_from_two() {
        let rule = "{project}";
        assert_eq!(names(&[PNG], rule, &[]).unwrap(), ["봄세일.png"]);
        assert_eq!(
            names(&[PNG], rule, &["봄세일.png"]).unwrap(),
            ["봄세일_2.png"]
        );
        assert_eq!(
            names(&[PNG], rule, &["봄세일.png", "봄세일_2.png"]).unwrap(),
            ["봄세일_3.png"]
        );
    }

    #[test]
    fn t9_4_tile_names_share_the_number_with_whole_files() {
        let set = [
            PNG,
            ExportFile {
                format: OutputFormat::Png,
                tile: Some((1, 1)),
            },
            ExportFile {
                format: OutputFormat::Jpg,
                tile: Some((2, 3)),
            },
            PDF,
            ExportFile {
                format: OutputFormat::Ai,
                tile: None,
            },
        ];
        let got = names(&set, "{project}_{n}", &["봄세일_1_r2c3.jpg"]).unwrap();
        assert_eq!(
            got,
            [
                "봄세일_2.png",
                "봄세일_2_r1c1.png",
                "봄세일_2_r2c3.jpg",
                "봄세일_2.pdf",
                "봄세일_2.ai"
            ]
        );
    }

    #[test]
    fn t9_5_always_existing_names_stop_at_the_try_limit() {
        for rule in ["{project}_{n}", "{project}"] {
            let mut calls = 0;
            let got = export_names(&[PNG], rule, &ctx(), |_| {
                calls += 1;
                true
            });
            assert_eq!(got, Err(InvalidKind::TooMany), "{rule}");
            assert_eq!(calls, MAX_N, "{rule}");
        }
    }

    #[test]
    fn t9_7_korean_length_is_counted_in_chars_not_bytes() {
        let max = limits().file_name_max_chars;
        let long = "가".repeat(max);
        let ctx = FileNameCtx {
            project: &long,
            ..ctx()
        };
        let got = export_names(&[PNG], "{project}", &ctx, |_| false).unwrap();
        assert_eq!(got, [format!("{long}.png")]);
        assert!(got[0].len() > 255);
        let taken = format!("{long}.png");
        assert_eq!(
            export_names(&[PNG], "{project}", &ctx, |name| name == taken),
            Err(InvalidKind::NameTooLong)
        );
    }

    #[test]
    fn t9_9_number_growing_past_limit_is_name_too_long() {
        let max = limits().file_name_max_chars;
        let long = "a".repeat(max - 1);
        let ctx = FileNameCtx {
            project: &long,
            ..ctx()
        };
        let rule = "{project}{n}";
        let first = export_names(&[PNG], rule, &ctx, |_| false).unwrap();
        assert_eq!(first, [format!("{long}1.png")]);
        assert_eq!(
            export_names(&[PNG], rule, &ctx, |_| true),
            Err(InvalidKind::NameTooLong)
        );
    }

    #[test]
    fn t9_forbidden_value_chars_become_underscore_and_rule_errors_pass_through() {
        let ctx = FileNameCtx {
            project: "a/b",
            ..ctx()
        };
        assert_eq!(
            export_names(&[PDF], "{project}_{n}", &ctx, |_| false).unwrap(),
            ["a_b_1.pdf"]
        );
        assert_eq!(
            names(&[PNG], "{size}", &[]),
            Err(InvalidKind::Token {
                name: "size".into()
            })
        );
        assert_eq!(names(&[PNG], "a:{n}", &[]), Err(InvalidKind::Filename));
    }
}
