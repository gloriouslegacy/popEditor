use super::*;
use Effort::{High, Low, Medium, Xhigh};

fn base<'a>(base: &'a str, label: &'a str, efforts: &[(Effort, &'a str)]) -> Base<'a> {
    Base {
        base,
        label,
        efforts: efforts.to_vec(),
    }
}

#[test]
fn t18_2_bases_in_first_seen_order_with_sorted_efforts() {
    let rows = [
        ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
        ("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-4-carbon-medium", "Gemini 4 Carbon (Medium)"),
        ("gemini-4-hydrogen-xhigh", "Gemini 4 Hydrogen (XHigh)"),
    ];
    assert_eq!(
        split(&rows),
        [
            base(
                "gemini-4-carbon",
                "Gemini 4 Carbon",
                &[
                    (Low, "gemini-4-carbon-low"),
                    (Medium, "gemini-4-carbon-medium"),
                    (High, "gemini-4-carbon-high"),
                ],
            ),
            base(
                "gemini-4-hydrogen",
                "Gemini 4 Hydrogen",
                &[
                    (Medium, "gemini-4-hydrogen-medium"),
                    (Xhigh, "gemini-4-hydrogen-xhigh"),
                ],
            ),
        ]
    );
}

#[test]
fn t18_2_suffix_and_label_ignore_ascii_case() {
    let rows = [
        ("Gemini-X-HIGH", "Gemini X (high)"),
        ("Gemini-X-XHigh", "Gemini X (XHIGH)"),
    ];
    assert_eq!(
        split(&rows),
        [base(
            "Gemini-X",
            "Gemini X",
            &[(High, "Gemini-X-HIGH"), (Xhigh, "Gemini-X-XHigh")]
        )]
    );
}

#[test]
fn t18_2_label_kept_when_no_suffix_or_other_parens() {
    let rows = [
        ("gemini-flash", "Gemini Flash"),
        ("gemini-pro-low", "Gemini Pro (Preview)"),
        ("gemini-max-max", "Gemini Max (Max)"),
    ];
    assert_eq!(
        split(&rows),
        [
            base("gemini-flash", "Gemini Flash", &[]),
            base(
                "gemini-pro",
                "Gemini Pro (Preview)",
                &[(Low, "gemini-pro-low")]
            ),
            base("gemini-max-max", "Gemini Max (Max)", &[]),
        ]
    );
}

#[test]
fn t18_2_plain_id_dropped_when_same_base_has_suffix() {
    let rows = [
        ("gemini-4-carbon", "Carbon Plain"),
        ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
        ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
        ("gemini-4-carbon", "Carbon Plain Again"),
    ];
    assert_eq!(
        split(&rows),
        [
            base(
                "gemini-4-carbon",
                "Gemini 4 Carbon",
                &[(High, "gemini-4-carbon-high")]
            ),
            base("gemini-4-hydrogen", "Gemini 4 Hydrogen", &[]),
        ]
    );
}

#[test]
fn t18_2_same_base_and_effort_keeps_first() {
    let rows = [
        ("gemini-4-carbon-low", "Gemini 4 Carbon (Low)"),
        ("gemini-4-carbon-LOW", "Other (Low)"),
    ];
    assert_eq!(
        split(&rows),
        [base(
            "gemini-4-carbon",
            "Gemini 4 Carbon",
            &[(Low, "gemini-4-carbon-low")]
        )]
    );
}

#[test]
fn t18_2_dash_only_or_leading_dash_is_not_split() {
    let rows = [("low", "Low"), ("-high", "High (High)")];
    assert_eq!(
        split(&rows),
        [base("low", "Low", &[]), base("-high", "High", &[])]
    );
}

#[test]
fn t18_2_empty_input() {
    assert!(split(&[]).is_empty());
}

#[test]
fn t18_3_fit_lowers_to_highest_below_or_lowest() {
    let carbon = base(
        "c",
        "C",
        &[(Low, "c-low"), (Medium, "c-medium"), (High, "c-high")],
    );
    assert_eq!(carbon.fit(Xhigh), Some(High));
    assert_eq!(carbon.fit(Effort::Max), Some(High));
    assert_eq!(carbon.fit(Medium), Some(Medium));
    let upper = base("u", "U", &[(High, "u-high"), (Xhigh, "u-xhigh")]);
    assert_eq!(upper.fit(Low), Some(High));
    assert_eq!(upper.fit(Medium), Some(High));
    assert_eq!(base("p", "P", &[]).fit(High), None);
}

#[test]
fn t18_3_cli_id_is_original_id() {
    let rows = [
        ("gemini-4-carbon-HIGH", "Gemini 4 Carbon (High)"),
        ("gemini-flash", "Gemini Flash"),
    ];
    let bases = split(&rows);
    assert_eq!(bases[0].cli_id(Some(High)), Some("gemini-4-carbon-HIGH"));
    assert_eq!(bases[0].cli_id(Some(Low)), None);
    assert_eq!(bases[0].cli_id(None), None);
    assert_eq!(bases[1].cli_id(None), Some("gemini-flash"));
    assert_eq!(bases[1].cli_id(Some(Medium)), None);
}
