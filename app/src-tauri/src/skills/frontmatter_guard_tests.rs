// 줄 꼴 허용 목록 시험(frontmatter_guard.rs 의 `mod tests`): T15.12 깨짐 판정 중 별칭·흐름 꼴·줄 꼴.
use crate::skills::frontmatter::{read, FrontError};

#[test]
fn lookalikes_are_not_broken() {
    let fronts = [
        "name: a\ndescription: |\n  *bold* & more\n  !important\n  - *x\n",
        "name: a\ndescription: Use *bold* & !this\n",
        "name: a # &comment *x\ndescription: d\n# *star comment\n",
        "name: a\ndescription: \"*quoted\"\nlicense: 'a: b'\n",
        "name: a\ndescription: d\nmetadata:\n  author: \"*x\"\n  # note\n",
        "name: a\ndescription: \"\u{feff}\"\n",
    ];
    for front in fronts {
        assert!(read(front).is_ok(), "{front}");
    }
}

#[test]
fn marks_only_count_where_a_node_starts() {
    const ALIAS: &str = "alias anchor or tag";
    let broken = [
        ("other:\n  - {a: b, c: &x d}\n", ALIAS),
        ("other:\n  [a: b, &x y]\n", ALIAS),
        ("other: [*a]\n", ALIAS),
        ("k: !tag v\n", ALIAS),
        ("other:\n  *a\n", ALIAS),
        ("other:\n  - &a x\n", ALIAS),
        ("other: ['it''s', *a]\n", ALIAS),
        ("other: [\"a\\\"\", *a] # c\n", ALIAS),
        ("other:\n  ? &a x\n", "line form"),
        ("? x\n", "line form"),
        ("other: [a!b, c*d]\n", ALIAS),
        ("other: |\n    x\n  *a\n", ALIAS),
        ("other:\n  - - x\n", "line form"),
        ("other: a: b\n", "line form"),
        ("other: x\n  k: v\n", "line form"),
    ];
    for (rest, cause) in broken {
        let front = format!("name: a\ndescription: d\n{rest}");
        assert_eq!(read(&front), Err(FrontError::Broken(cause)), "{front:?}");
    }
    let fine = [
        "license: MIT & Apache\n",
        "note: 5 * 3\n",
        "other: x *a\n",
        "other: ['*a', \"&b\", a: 'x']\n",
        "other: |\n  *a\n  &b !c\n",
    ];
    for rest in fine {
        let front = format!("name: a\ndescription: \"use *bold*\"\n{rest}");
        assert!(read(&front).is_ok(), "{front}");
    }
}

#[test]
fn flow_must_close_on_its_line() {
    let broken = [
        "k: [a,\nname: x]\n",
        "other: [\n  a\n]\n",
        "other: {a: 1,\n  b: 2}\n",
        "other: {\n  k: v\n  }\nnote: Use *bold*\n",
        "other: [\"a\\\"\", # c\n  *a]\n",
        "other: [a\n",
        "other: [\"a\nname: &x y\n",
    ];
    for rest in broken {
        let front = format!("name: a\ndescription: d\n{rest}");
        let cause = FrontError::Broken("multi-line flow");
        assert_eq!(read(&front), Err(cause), "{front:?}");
    }
    for rest in ["other: [a, b]\n", "other: {a: 1}\n", "other: \"x [\"\n"] {
        let front = format!("name: a\ndescription: d\n{rest}");
        assert!(read(&front).is_ok(), "{front}");
    }
}

#[test]
fn only_allowed_line_forms_pass() {
    const QUOTE: &str = "bad quoted value";
    let cases = [
        ("\"a: b\": *z\n", QUOTE),
        ("x:\n  k:\t*z\n", "tab outside block"),
        ("x: {\"a\":*b}\n", "alias anchor or tag"),
        ("x: [\"a\":&b 1]\n", "alias anchor or tag"),
        ("\"name\": evil\n", QUOTE),
        ("x: [a]], [\n", "flow form"),
        ("x: \"\nname: good\n\"\n", QUOTE),
        ("%TAG ! tag:x,2000:\n", "line form"),
    ];
    for (rest, cause) in cases {
        let front = format!("name: good\ndescription: d\n{rest}");
        assert_eq!(read(&front), Err(FrontError::Broken(cause)), "{front:?}");
    }
    let tab = "name: foo\t# x\ndescription: d\n";
    assert_eq!(read(tab), Err(FrontError::Broken("tab outside block")));
}

#[test]
fn comments_and_marks_do_not_split_values() {
    const NESTED: &str = "nested value";
    const AFTER: &str = "plain after comment";
    const BLOCK: &str = "block indent";
    const ALIAS: &str = "alias anchor or tag";
    let broken = [
        ("name:\n  \"q\"\ndescription: d\n", NESTED),
        ("name:\n  [a, b]\ndescription: d\n", NESTED),
        ("name:\n  # c\n  'q'\ndescription: d\n", NESTED),
        ("name:\n  |\n   hid\ndescription: d\n", NESTED),
        (
            "name: a\ndescription: d\nmetadata:\n  popeditor-where:\n    |\n     edit\n",
            NESTED,
        ),
        (
            "name: a\ndescription: d\nother: |\n  a\n# c\n  x: *z\n",
            BLOCK,
        ),
        ("name: a\ndescription: d\nother: |\n# c\n  x: *z\n", BLOCK),
        ("name: a\ndescription: a #c\n  b\n", AFTER),
        ("name: a\ndescription: d\nx: a\n# c\n  b\n", AFTER),
        (
            "name: a\ndescription: first\n  second # c\n  # comment line\n  third\n",
            AFTER,
        ),
        ("name: foo\n  *z\ndescription: d\n", ALIAS),
        ("name: a\ndescription: d\nother: x\n  *continued\n", ALIAS),
        ("name: a\ndescription: d\nother: x\n  &a y\n", ALIAS),
        ("name: a\ndescription: d\nother: x\n  !t y\n", ALIAS),
    ];
    for (front, cause) in broken {
        assert_eq!(read(front), Err(FrontError::Broken(cause)), "{front:?}");
    }
    let fine = [
        "metadata:\n  a: x\n# c\n  b: y\n",
        "other: |\n  a\n# c\nnote: x\n",
        "other: a\n  b # c\n  # tail\nnote: x\n",
        "other: a # c\nnote: x\n",
    ];
    for rest in fine {
        let front = format!("name: a\ndescription: d\n{rest}");
        assert!(read(&front).is_ok(), "{front}");
    }
}
