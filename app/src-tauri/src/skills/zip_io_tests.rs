use super::*;

const MD: &[u8] =
    b"---\nname: copy-polish\ndescription: \"\"\nlicense: MIT\nx-unknown:\n  - keep\n---\n# body\r\n";

fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
}

fn deflated() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn make(entries: &[(&str, &[u8])], options: SimpleFileOptions) -> Vec<u8> {
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        if name.ends_with('/') {
            w.add_directory(*name, options).unwrap();
        } else {
            w.start_file(*name, options).unwrap();
            w.write_all(data).unwrap();
        }
    }
    w.finish().unwrap().into_inner()
}

/// 이름을 같은 길이의 다른 바이트로 바꾼다(지역·중앙 헤더 모두) — 쓰기 쪽이 받지 않는 이름을 만든다.
fn rename(mut zip: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut at = 0;
    while let Some(pos) = zip[at..].windows(from.len()).position(|w| w == from) {
        zip[at + pos..at + pos + to.len()].copy_from_slice(to);
        at += pos + to.len();
    }
    zip
}

/// 항목 하나짜리 zip 의 지역 헤더(offset `local`)·중앙 헤더(offset `central`) u16 칸에 OR.
fn or_u16(mut zip: Vec<u8>, local: usize, central: usize, value: u16) -> Vec<u8> {
    let cd = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    for at in [local, cd + central] {
        let old = u16::from_le_bytes([zip[at], zip[at + 1]]);
        zip[at..at + 2].copy_from_slice(&(old | value).to_le_bytes());
    }
    zip
}

fn broken_err(file: &str) -> AppError {
    AppError::new(ErrorCode::FileBroken, &[("file", file)])
}

fn size_err(file: &str, limit: &str) -> AppError {
    AppError::new(ErrorCode::FileSize, &[("file", file), ("limit", limit)])
}

fn skill_cap() -> usize {
    let l = popeditor_core::limits::get();
    l.skill_body_max_bytes + l.skill_frontmatter_max_bytes
}

#[test]
fn t15_9_export_round_trip_keeps_bytes_and_is_reproducible() {
    let zip = write_zip("copy-polish", MD).unwrap();
    assert_eq!(zip, write_zip("copy-polish", MD).unwrap());
    let mut archive = ZipArchive::new(Cursor::new(zip.as_slice())).unwrap();
    assert_eq!(archive.len(), 1);
    let entry = archive.by_index(0).unwrap();
    assert_eq!(entry.name_raw(), b"copy-polish/SKILL.md");
    assert_eq!(entry.compression(), CompressionMethod::Stored);
    assert_eq!(entry.last_modified(), Some(DateTime::default()));
    drop(entry);
    let found = read_zip(&zip).unwrap();
    assert_eq!(
        found,
        ZipFound {
            skill_md: MD.to_vec(),
            skipped: 0
        }
    );
}

#[test]
fn t15_1_reads_top_or_one_folder_down_and_counts_other_files() {
    let top = make(
        &[("SKILL.md", MD), ("ref/a.md", b"a"), ("ref/", b"")],
        deflated(),
    );
    assert_eq!(read_zip(&top).unwrap().skipped, 1);
    let nested = make(
        &[
            ("s/", b""),
            ("s/SKILL.md", MD),
            ("s/run.sh", b"x"),
            ("s/deep/SKILL.md", MD),
        ],
        deflated(),
    );
    assert_eq!(
        read_zip(&nested).unwrap(),
        ZipFound {
            skill_md: MD.to_vec(),
            skipped: 2
        }
    );
}

#[test]
fn t15_1_missing_or_two_skill_md_is_broken() {
    let cases = [
        make(&[("README.md", MD), ("a/b/SKILL.md", MD)], stored()),
        make(&[("skill.md", MD)], stored()),
        make(&[("SKILL.md/", b"")], stored()),
        make(&[("a/SKILL.md", MD), ("b/SKILL.md", MD)], stored()),
        make(&[("SKILL.md", MD), ("a/SKILL.md", MD)], stored()),
    ];
    for zip in cases {
        assert_eq!(read_zip(&zip), Err(broken_err(SKILL_FILE)));
    }
}

#[test]
fn t15_1_path_escape_and_odd_names_are_rejected() {
    let ok = |name: &'static str| make(&[(name, b"x"), ("SKILL.md", MD)], stored());
    let cases = [
        rename(ok("xx/a.md"), b"xx/a.md", b"../a.md"),
        rename(ok("a/xx/b.md"), b"a/xx/b", b"a/../b"),
        rename(ok("xetc/a"), b"xetc/a", b"/etc/a"),
        rename(ok("a_b.md"), b"a_b", b"a\\b"),
        rename(ok("Cx/a.md"), b"Cx/a", b"C:/a"),
        rename(ok("a_b.md"), b"a_b", b"a\0b"),
    ];
    for zip in cases {
        assert_rejected(&zip, "unsafe path");
    }
}

fn assert_rejected(zip: &[u8], reason: &str) {
    let err = read_zip(zip).unwrap_err();
    assert_eq!(err, broken_err(ZIP_FILE));
    assert!(err.cause().unwrap().ends_with(reason), "{err:?}");
}

#[test]
fn t15_1_symlink_encrypted_and_other_methods_are_rejected() {
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("SKILL.md", stored()).unwrap();
    w.write_all(MD).unwrap();
    w.add_symlink("ref/link", "../../etc/passwd", stored())
        .unwrap();
    let link = w.finish().unwrap().into_inner();
    let one = make(&[("SKILL.md", MD)], stored());
    let encrypted = or_u16(one.clone(), 6, 8, 1);
    let bzip2 = or_u16(one, 8, 10, 12);
    assert_rejected(&link, "symlink");
    assert_rejected(&encrypted, "encrypted");
    assert_rejected(&bzip2, "compression method");
}

#[test]
fn t15_1_skill_md_size_is_counted_while_inflating() {
    let cap = skill_cap();
    let want = AppError::new(
        ErrorCode::FileSizeKib,
        &[("file", SKILL_FILE), ("limit", "128")],
    );
    let exact = vec![b'a'; cap];
    let found = read_zip(&make(&[("SKILL.md", &exact)], stored())).unwrap();
    assert_eq!(found.skill_md.len(), cap);
    let over = vec![b'a'; cap + 1];
    let got = read_zip(&make(&[("SKILL.md", &over)], stored()));
    assert_eq!(got, Err(want.clone()));
    let bomb = make(&[("SKILL.md", &vec![0u8; 16 << 20])], deflated());
    assert!(bomb.len() < 64 << 10, "bomb zip is small: {}", bomb.len());
    let err = read_zip(&bomb).unwrap_err();
    assert_eq!(err, want);
    assert_eq!(err.cause(), Some("zip SKILL.md inflated past limit"));
}

#[test]
fn t15_1_zip_bytes_and_entry_count_limits() {
    let l = popeditor_core::limits::get();
    let big = vec![0u8; l.skill_zip_max_bytes + 1];
    assert_eq!(read_zip(&big), Err(size_err(ZIP_FILE, "50")));
    let names: Vec<String> = (0..=l.skill_zip_max_entries)
        .map(|i| format!("{i}/"))
        .collect();
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for name in &names {
        w.add_directory(name.as_str(), stored()).unwrap();
    }
    let mut fake_eocd = EOCD_SIG.to_vec();
    fake_eocd.resize(EOCD_LEN, 0);
    w.set_raw_comment(fake_eocd.into()).unwrap();
    let many = w.finish().unwrap().into_inner();
    let n = l.skill_zip_max_entries.to_string();
    let want = AppError::new(ErrorCode::TooMany, &[("field", "entries"), ("n", &n)]);
    let err = read_zip(&many).unwrap_err();
    assert_eq!(err, want);
    let cause = format!("zip entries={}", names.len());
    assert_eq!(err.cause(), Some(cause.as_str()));
}

#[test]
fn t15_1_zip64_markers_are_broken() {
    let one = make(&[("SKILL.md", MD)], stored());
    let eocd = one.len() - EOCD_LEN;
    let mut total = one.clone();
    total[eocd + 10..eocd + 12].copy_from_slice(&u16::MAX.to_le_bytes());
    let mut size = one.clone();
    size[eocd + 12..eocd + 16].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut locator = one[..eocd].to_vec();
    locator.extend_from_slice(ZIP64_LOCATOR_SIG);
    locator.extend_from_slice(&[0; ZIP64_LOCATOR_LEN - 4]);
    locator.extend_from_slice(&one[eocd..]);
    for zip in [total, size, locator] {
        assert_rejected(&zip, "zip64");
    }
}

#[test]
fn t15_1_duplicate_names_are_broken() {
    let twice = rename(
        make(&[("SKILL.md", MD), ("SKILX.md", MD)], stored()),
        b"SKILX.md",
        b"SKILL.md",
    );
    assert_rejected(&twice, "zip duplicate names");
}

#[test]
fn t15_1_not_a_zip_is_broken() {
    assert_eq!(read_zip(b"not a zip"), Err(broken_err(ZIP_FILE)));
    assert_eq!(read_zip(b""), Err(broken_err(ZIP_FILE)));
}
