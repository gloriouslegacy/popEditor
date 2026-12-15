// 앞머리 시험(frontmatter.rs 의 `mod tests`): 나누기 오류 구분, T15.9 기본값·모르는 칸 보존·왕복, T15.12 깨짐 판정.
use super::*;

fn meta(front: &str) -> Meta {
    read(front).expect("readable front")
}

fn with_description(value: &str) -> String {
    format!("name: n\ndescription: {value}")
}

const RICH: &str = "\
# top comment
name: brand-tone
description: >-
  Keeps the brand
  voice steady.
license: MIT  # keep
allowed-tools: Read Write
metadata:
    author: someone
    popeditor-title: 'Brand tone'
    version: \"1.0\"
compatibility: |
  *any* tool
  & more
";

#[test]
fn split_separates_front_and_body() {
    let (front, body) = split(b"---\nname: a\n---\nbody\n---\n").expect("split");
    assert_eq!((front.as_str(), body), ("name: a\n", "body\n---\n"));
    let (front, body) = split(b"---\nname: a\n---").expect("fence at end");
    assert_eq!((front.as_str(), body), ("name: a\n", ""));
    let (front, body) = split(b"---\n---\nbody").expect("empty front");
    assert_eq!((front.as_str(), body), ("", "body"));
}

#[test]
fn split_normalizes_crlf_in_front_only() {
    let (front, body) =
        split(b"---\r\nname: a\r\ndescription: d\r\n---\r\nline\r\n").expect("split");
    assert_eq!(front, "name: a\ndescription: d\n");
    assert_eq!(body, "line\r\n");
}

#[test]
fn split_drops_leading_bom_and_join_writes_none() {
    let (front, body) = split(b"\xef\xbb\xbf---\nname: a\n---\nbody").expect("bom");
    assert_eq!((front.as_str(), body), ("name: a\n", "body"));
    assert_eq!(join(&front, body), "---\nname: a\n---\nbody");
}

#[test]
fn crlf_front_is_saved_with_lf() {
    let doc = b"---\r\nname: a\r\ndescription: d\r\n---\r\nline\r\n";
    let (front, body) = split(doc).expect("split");
    let out = join(&write(&front, &meta(&front)).expect("write"), body);
    assert_eq!(out, "---\nname: a\ndescription: d\n---\nline\r\n");
}

#[test]
fn split_tells_errors_apart() {
    let cases: [(&[u8], FrontError); 9] = [
        (b"name: a\n---\n", FrontError::Missing),
        (b"", FrontError::Missing),
        (b"--- \nname: a\n---\n", FrontError::Missing),
        (b"\xef\xbb\xbfname: a\n---\n", FrontError::Missing),
        (b"---\nname: a\n", FrontError::Unclosed),
        (b"---", FrontError::Unclosed),
        (b"---\nname: a\n--- \n", FrontError::Unclosed),
        (b"---\nname: \xff\n---\n", FrontError::BadUtf8),
        (b"---\nname: a\n---\n\xc3\x28", FrontError::BadUtf8),
    ];
    for (bytes, want) in cases {
        assert_eq!(split(bytes).map(|_| ()), Err(want), "{bytes:?}");
    }
}

#[test]
fn split_front_limit_is_inclusive() {
    let max = limits::get().skill_frontmatter_max_bytes;
    let line = format!("#{}\n", "a".repeat(max - 2));
    let doc = format!("---\n{line}---\nbody");
    assert_eq!(split(doc.as_bytes()).map(|(f, _)| f.len()), Ok(max));
    let over = format!("---\n{line}x\n---\nbody");
    assert_eq!(
        split(over.as_bytes()).map(|_| ()),
        Err(FrontError::TooLarge)
    );
    let unclosed = format!("---\n{line}{line}");
    assert_eq!(
        split(unclosed.as_bytes()).map(|_| ()),
        Err(FrontError::TooLarge)
    );
}

#[test]
fn missing_app_fields_use_defaults() {
    let m = meta("name: brand-tone\ndescription: d\n");
    let want = Meta {
        name: "brand-tone".into(),
        description: "d".into(),
        title: "brand-tone".into(),
        when: When::Manual,
        place: Where::Both,
        enabled: true,
    };
    assert_eq!(m, want);
    assert_eq!(meta("name: brand-tone\ndescription: d\nmetadata:\n"), want);
}

#[test]
fn reads_app_fields() {
    let m = meta(
        "name: a\ndescription: d\nmetadata:\n  popeditor-title: \"Title\"\n  popeditor-when: auto\n  popeditor-where: \"edit\"\n  popeditor-enabled: \"false\"\n",
    );
    assert_eq!(
        (m.title.as_str(), m.when, m.place, m.enabled),
        ("Title", When::Auto, Where::Edit, false)
    );
    for (raw, want) in [
        ("generate,edit", Where::Both),
        (" edit , generate ", Where::Both),
        ("generate", Where::Generate),
        ("edit,edit", Where::Edit),
    ] {
        let front = format!("name: a\ndescription: d\nmetadata:\n  popeditor-where: \"{raw}\"\n");
        assert_eq!(meta(&front).place, want, "{raw}");
    }
}

#[test]
fn odd_app_values_fall_back_to_defaults() {
    let front = "name: a\ndescription: d\nmetadata:\n  popeditor-when: sometimes\n  popeditor-where: generate,print\n  popeditor-enabled: yes\n";
    let m = meta(front);
    assert_eq!(
        (m.when, m.place, m.enabled),
        (When::Manual, Where::Both, true)
    );
    assert_eq!(
        meta("name: a\ndescription: d\nmetadata:\n  popeditor-title: \"  \"\n").title,
        "a"
    );
    let fit = "t".repeat(limits::get().skill_title_max_chars);
    let front = format!("name: a\ndescription: d\nmetadata:\n  popeditor-title: {fit}\n");
    assert_eq!(meta(&front).title, fit);
}

#[test]
fn long_title_is_cut_by_chars_and_write_puts_cut_title() {
    let max = limits::get().skill_title_max_chars;
    for c in ['t', '\u{AC00}'] {
        let long = c.to_string().repeat(max + 1);
        let front = format!("name: a\ndescription: d\nmetadata:\n  popeditor-title: \"{long}\"\n");
        let m = meta(&front);
        let cut = c.to_string().repeat(max);
        assert_eq!(m.title, cut, "{c}");
        let out = write(&front, &m).expect("write");
        let want = format!("name: a\ndescription: d\nmetadata:\n  popeditor-title: \"{cut}\"\n");
        assert_eq!(out, want, "{c}");
    }
}

#[test]
fn reads_value_forms() {
    let cases = [
        ("plain value # comment\n", "plain value"),
        ("'it''s # not a comment'\n", "it's # not a comment"),
        (
            "\"a\\\"b\\\\c\\u00e9\\n\\t/\\/\"  # c\n",
            "a\"b\\c\u{e9}\n\t//",
        ),
        (
            "|\n  line1\n\n    indented\n  line2\n",
            "line1\n\n  indented\nline2\n",
        ),
        ("|-\n  x\n", "x"),
        ("|+\n  x\n", "x\n"),
        (">\n  a\n  b\n\n  c\n", "a b\nc\n"),
        (">-\n  a\n    b\n  c\n", "a\n  b\nc"),
        (
            "first\n  second\n  third # c\n  # comment line\n",
            "first second third",
        ),
        ("\n  only here\n", "only here"),
        ("\n", ""),
        ("|\n", ""),
        ("\u{a0}d\u{3000}  # c\n", "\u{a0}d\u{3000}"),
    ];
    for (value, want) in cases {
        assert_eq!(
            meta(&with_description(value)).description,
            want,
            "{value:?}"
        );
    }
}

#[test]
fn reads_rich_front() {
    let m = meta(RICH);
    assert_eq!(m.name, "brand-tone");
    assert_eq!(m.description, "Keeps the brand voice steady.");
    assert_eq!(m.title, "Brand tone");
}

#[test]
fn broken_fronts_are_rejected() {
    const ALIAS: &str = "alias anchor or tag";
    const META: &str = "metadata not a mapping";
    const NESTED: &str = "nested value";
    const QUOTE: &str = "bad quoted value";
    const BREAK: &str = "stray line break";
    const MULTI: &str = "multi-line flow";
    let cases = [
        ("description: d\n", "missing name"),
        ("name: a\n", "missing description"),
        ("name: *a\ndescription: d\n", ALIAS),
        ("name: &a x\ndescription: d\n", ALIAS),
        ("name: !!str x\ndescription: d\n", ALIAS),
        ("name: a\ndescription: d\nother:\n  - *x\n", ALIAS),
        ("name: a\ndescription: d\nother:\n  key: &x v\n", ALIAS),
        ("name: a\ndescription: d\nother: [&a x, *a]\n", ALIAS),
        ("name: a\ndescription: d\nother: {k: !t v}\n", ALIAS),
        ("name: a\ndescription: d\nother: [\n  *a,\n]\n", MULTI),
        ("name: a\ndescription: d\nother:\n  k: [\n  x, *a]\n", MULTI),
        ("name: a\ndescription: d\n- [x, &a y]\n", ALIAS),
        ("name: a\ndescription: d\n<<: {}\n", "line form"),
        ("name: a\nname: b\ndescription: d\n", "duplicate key"),
        (
            "name: a\ndescription: d\nmetadata: {popeditor-title: x}\n",
            META,
        ),
        ("name: a\ndescription: d\nmetadata: x\n", META),
        (
            "name: a\ndescription: d\nmetadata:\n  popeditor-title:\n    deep: x\n",
            NESTED,
        ),
        (
            "name: a\ndescription: d\nmetadata:\n  popeditor:\n    title: x\n",
            NESTED,
        ),
        (
            "name: a\ndescription: d\nmetadata:\n  popeditor-where:\n    - generate\n",
            NESTED,
        ),
        (
            "name: a\ndescription: d\nmetadata:\n  author: [a, b]\n",
            "flow value",
        ),
        (
            "name: a\ndescription: d\nmetadata:\n    a: x\n  b: y\n",
            "metadata indent",
        ),
        (
            "name: a\ndescription: d\nmetadata:\n  a: x\n  a: y\n",
            "duplicate key",
        ),
        ("name: \"abc\ndescription: d\n", QUOTE),
        ("name: \"a\"b\ndescription: d\n", QUOTE),
        ("name: \"a\\q\"\ndescription: d\n", QUOTE),
        ("name: \"a\\ud800\"\ndescription: d\n", QUOTE),
        ("name: \"a\\u+041\"\ndescription: d\n", QUOTE),
        ("name: \"a\\u00\"\ndescription: d\n", QUOTE),
        ("name: \"a\n  b\"\ndescription: d\n", QUOTE),
        ("name: |2\n  x\ndescription: d\n", "block header"),
        ("name: |\n    x\n  y\ndescription: d\n", "block indent"),
        ("name: [a]\ndescription: d\n", "flow value"),
        ("name:\n  first: x\ndescription: d\n", NESTED),
        ("  name: a\ndescription: d\n", "top level indent"),
        ("\tname: a\ndescription: d\n", "tab outside block"),
        ("- a\n", "top level not a mapping"),
        ("name a\ndescription: d\n", "top level not a mapping"),
        ("name: a\rb\ndescription: d\n", BREAK),
        ("name: a\ndescription: d\r\n", BREAK),
        ("name: a\u{85}b\ndescription: d\n", BREAK),
        ("name: a\u{2028}b\ndescription: d\n", BREAK),
        ("name: a\ndescription: d\u{2029}\n", BREAK),
    ];
    for (front, cause) in cases {
        assert_eq!(read(front), Err(FrontError::Broken(cause)), "{front:?}");
    }
}

#[test]
fn unchanged_write_keeps_every_byte() {
    assert_eq!(write(RICH, &meta(RICH)).as_deref(), Ok(RICH));
    let odd = "name: a\ndescription: d\nmetadata:\n  popeditor-when: sometimes\n  popeditor-where: edit, generate\n";
    assert_eq!(write(odd, &meta(odd)).as_deref(), Ok(odd));
    let doc = format!("---\n{RICH}---\n# Body\r\n\n*text*\n");
    let (front, body) = split(doc.as_bytes()).expect("split");
    let out = join(&write(&front, &meta(&front)).expect("write"), body);
    assert_eq!(out, doc);
}

#[test]
fn write_changes_only_our_lines() {
    let m = Meta {
        name: "brand-voice".into(),
        description: "Short.".into(),
        title: "New title".into(),
        when: When::Auto,
        place: Where::Generate,
        enabled: false,
    };
    let out = write(RICH, &m).expect("write");
    let want = "\
# top comment
name: \"brand-voice\"
description: \"Short.\"
license: MIT  # keep
allowed-tools: Read Write
metadata:
    author: someone
    popeditor-title: \"New title\"
    version: \"1.0\"
    popeditor-when: \"auto\"
    popeditor-where: \"generate\"
    popeditor-enabled: \"false\"
compatibility: |
  *any* tool
  & more
";
    assert_eq!(out, want);
    assert_eq!(meta(&out), m);
}

#[test]
fn write_adds_metadata_where_it_belongs() {
    let mut m = meta("name: a\ndescription: d\n");
    m.when = When::Auto;
    let out = write("name: a\ndescription: d\nlicense: MIT\n", &m).expect("write");
    assert_eq!(
        out,
        "name: a\ndescription: d\nlicense: MIT\nmetadata:\n  popeditor-when: \"auto\"\n"
    );
    let out = write("name: a\nmetadata:\n# c\ndescription: d\n", &m).expect("write");
    assert_eq!(
        out,
        "name: a\nmetadata:\n  popeditor-when: \"auto\"\n# c\ndescription: d\n"
    );
    m.description = "e".into();
    let out = write("name: a\nmetadata:\n   x: y\ndescription: d\n", &m).expect("write");
    assert_eq!(
        out,
        "name: a\nmetadata:\n   x: y\n   popeditor-when: \"auto\"\ndescription: \"e\"\n"
    );
    assert_eq!(meta(&out), m);
}

#[test]
fn shallow_comment_does_not_end_metadata() {
    let front = "name: a\ndescription: d\nmetadata:\n  a: x\n# c\n  popeditor-when: auto\n";
    let mut m = meta(front);
    assert_eq!(m.when, When::Auto);
    assert_eq!(write(front, &m).as_deref(), Ok(front));
    m.enabled = false;
    let want = format!("{front}  popeditor-enabled: \"false\"\n");
    assert_eq!(write(front, &m), Ok(want));
}

#[test]
fn write_adds_line_break_before_appending() {
    let front = "name: a\ndescription: d";
    let mut m = meta(front);
    assert_eq!(write(front, &m).as_deref(), Ok(front));
    m.when = When::Auto;
    assert_eq!(
        write(front, &m).as_deref(),
        Ok("name: a\ndescription: d\nmetadata:\n  popeditor-when: \"auto\"\n")
    );
}

#[test]
fn quote_escapes_line_separators_and_bom() {
    assert_eq!(
        quote("a\u{85}\u{2028}\u{2029}\u{feff}b"),
        "\"a\\u0085\\u2028\\u2029\\ufeffb\""
    );
}

#[test]
fn rename_keeps_title() {
    let mut m = meta("name: a\ndescription: d\n");
    m.name = "b".into();
    let out = write("name: a\ndescription: d\n", &m).expect("write");
    assert_eq!(
        out,
        "name: \"b\"\ndescription: d\nmetadata:\n  popeditor-title: \"a\"\n"
    );
    assert_eq!(meta(&out), m);
}

#[test]
fn new_front_round_trips() {
    let mut m = Meta {
        name: "brand-tone".into(),
        description: String::new(),
        title: "brand-tone".into(),
        when: When::Manual,
        place: Where::Both,
        enabled: true,
    };
    assert_eq!(
        write("", &m).as_deref(),
        Ok("name: \"brand-tone\"\ndescription: \"\"\n")
    );
    m.description =
        "say \"hi\" \\ # not comment: ok\nnext\tline \u{1}\u{7f}\u{fffe}\u{2028}\u{feff} 브랜드 \u{1f600}".into();
    m.title = "'quoted' & *star* #1".into();
    m.place = Where::Edit;
    let out = write("", &m).expect("write");
    assert_eq!(meta(&out), m);
    assert_eq!(write(&out, &m).as_deref(), Ok(out.as_str()));
}
