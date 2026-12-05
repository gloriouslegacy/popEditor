// storage::assets: 자산 키·put_asset·popasset 해석과 응답(design-format F3·F4). 경로 조립은 검증된 AssetKey 만 받는다.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tauri::http::{header, Response, StatusCode, Uri};

use super::write_atomic;
use crate::error::{AppError, ErrorCode};

/// svg 응답 CSP — 스크립트·외부 자원 없이 인라인 스타일·data: 이미지만, 직접 열려도 sandbox.
const SVG_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox";
/// 폰트 응답에 CORS 허용을 반사하는 앱 출처(개발 서버 `http://localhost:<port>` 는 debug 빌드만).
const APP_ORIGINS: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

/// core `asset_key::is_valid` 를 통과한 키(`<sha256 64hex>.<ext>`)만 담는다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssetKey(String);

impl AssetKey {
    pub(crate) fn parse(key: &str) -> Option<Self> {
        popeditor_core::asset_key::is_valid(key).then(|| Self(key.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// 컨테이너 폴더 안 자산 파일 경로. 키가 검증돼 있어 폴더 밖으로 나갈 수 없다.
fn asset_path(dir: &Path, key: &AssetKey) -> PathBuf {
    dir.join(&key.0)
}

/// `bytes` 를 SHA-256 키로 `dir`(컨테이너의 `assets/`)에 원자적으로 쓴다. 같은 키 파일이 있으면 쓰지 않는다.
/// ext 는 png·jpg·svg·ttf·otf(jpeg → jpg). 실패 = E_SAVE.
pub(crate) fn put_asset(dir: &Path, bytes: &[u8], ext: &str) -> Result<AssetKey, AppError> {
    let ext = if ext == "jpeg" { "jpg" } else { ext };
    let hash: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let Some(key) = AssetKey::parse(&format!("{hash}.{ext}")) else {
        return Err(save_error(dir, None)
            .with_cause(format_args!("asset ext rejected ext={ext:?}"))
            .fault());
    };
    let path = asset_path(dir, &key);
    let result = fs::create_dir_all(dir).and_then(|()| {
        if path.try_exists()? {
            return Ok(false);
        }
        write_atomic(&path, bytes).map(|()| true).or_else(|e| {
            // 동시 put 이 같은 키를 먼저 바꿔 넣어 rename 이 실패한 경우(Windows): 내용 주소라 길이가 같으면 성공.
            match fs::metadata(&path) {
                Ok(m) if m.is_file() && m.len() == bytes.len() as u64 => {
                    log::warn!(target: "storage", "asset rename lost race, kept existing key={} err={e}", &hash[..12]);
                    Ok(false)
                }
                _ => Err(e),
            }
        })
    });
    match result {
        Ok(written) => {
            let size = bytes.len();
            log::debug!(target: "storage", "asset put key={} written={written} bytes={size}", &hash[..12]);
            Ok(key)
        }
        Err(e) => Err(save_error(dir, Some(key.as_str()))
            .with_cause(format_args!("asset write kind={:?} err={e}", e.kind()))),
    }
}

/// params `path` 는 컨테이너 폴더 이름 기준 상대 경로(`fonts/<키>` 등) — 절대 경로는 로그에만.
fn save_error(dir: &Path, file: Option<&str>) -> AppError {
    let folder = dir.file_name().unwrap_or_default().to_string_lossy();
    let rel = file.map_or_else(|| folder.to_string(), |f| format!("{folder}/{f}"));
    AppError::new(ErrorCode::Save, &[("path", &rel)])
}

/// 요청 URI → (영역, 나머지). `popasset://localhost/<영역>/<나머지>`(Windows `http://popasset.localhost/...` 도
/// wry 가 이 형태로 되돌려 줌) 또는 `popasset://<영역>/<나머지>`. 퍼센트 인코딩은 풀지 않는다(키 형식에서 거부).
pub(crate) fn split_uri(uri: &Uri) -> Option<(&str, &str)> {
    let host = uri.host()?;
    let path = uri.path().strip_prefix('/')?;
    if host == "localhost" {
        path.split_once('/')
    } else {
        Some((host, path))
    }
}

/// popasset 영역 + 나머지를 데이터 폴더 안 파일 경로로(배치는 design-format F3). 형식 밖이면 None.
/// builtin-fonts 는 여기서 다루지 않는다(boot 가 fonts 로 분기).
pub(crate) fn resolve(data_dir: &Path, area: &str, rest: &str) -> Option<PathBuf> {
    let (container, key) = match area {
        "fonts" => (data_dir.join("fonts"), rest),
        "preset" => (data_dir.join("presets").join("assets"), rest),
        // shortcut: tmp 배치는 F3 표에 없어 `tmp/assets/` 로 둠, tmp 를 쓰는 기능(F5 첨부) 착수 때 F3 에 확정.
        "tmp" => (data_dir.join("tmp").join("assets"), rest),
        "project" => {
            let (id, key) = rest.split_once('/')?;
            let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
            if id.len() != 16 || !id.bytes().all(hex) {
                return None;
            }
            (data_dir.join("projects").join(id).join("assets"), key)
        }
        _ => return None,
    };
    if !allowed_ext(area, key) {
        return None;
    }
    Some(asset_path(&container, &AssetKey::parse(key)?))
}

/// 영역별 허용 확장자: fonts·builtin-fonts 는 ttf·otf, 그 밖 영역은 png·jpg·svg.
pub(crate) fn allowed_ext(area: &str, name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match area {
        "fonts" | "builtin-fonts" => matches!(ext, "ttf" | "otf"),
        _ => matches!(ext, "png" | "jpg" | "svg"),
    }
}

/// 자산 파일 읽기. 일반 파일만(심볼릭 링크·폴더는 404, Windows 정션도 링크로 보여 404), 없으면 404,
/// 그 밖 I/O 오류는 WARN 후 500(경로·오류는 응답에 넣지 않음).
// shortcut: 검사와 읽기 사이에 파일이 링크로 바뀌는 경쟁은 막지 않음, 데이터 폴더에 외부 쓰기 주체가 생기면 다시 본다.
pub(crate) fn read_asset(path: &Path) -> Result<Cow<'static, [u8]>, StatusCode> {
    let result = fs::symlink_metadata(path).and_then(|m| {
        if !m.is_file() {
            return Err(io::ErrorKind::NotFound.into());
        }
        fs::read(path)
    });
    result.map(Cow::Owned).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            return StatusCode::NOT_FOUND;
        }
        log::warn!(target: "storage", "asset read failed path={} kind={:?} err={e}", path.display(), e.kind());
        StatusCode::INTERNAL_SERVER_ERROR
    })
}

/// 요청 Origin 이 앱 출처인가. `dev` 면 개발 서버 `http://localhost:<port>` 도 허용.
fn is_app_origin(origin: &str, dev: bool) -> bool {
    let dev_port = origin.strip_prefix("http://localhost:");
    APP_ORIGINS.contains(&origin)
        || (dev && dev_port.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
}

/// popasset 응답. 성공은 확장자별 Content-Type·nosniff(svg 는 CSP, 폰트는 `Vary: Origin` 과 앱 출처일 때
/// 그 Origin 반사 CORS 추가), 실패·모르는 확장자는 상태만(본문 없음).
pub(crate) fn asset_response(
    name: &str,
    origin: Option<&str>,
    body: Result<Cow<'static, [u8]>, StatusCode>,
) -> Response<Cow<'static, [u8]>> {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    let mime = match ext {
        "png" => Some("image/png"),
        "jpg" => Some("image/jpeg"),
        "svg" => Some("image/svg+xml"),
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        _ => None,
    };
    let builder = Response::builder().header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    let empty = Cow::Borrowed(&[][..]);
    let response = match (body, mime) {
        (Ok(body), Some(mime)) => {
            let builder = builder.header(header::CONTENT_TYPE, mime);
            let builder = match ext {
                "svg" => builder.header(header::CONTENT_SECURITY_POLICY, SVG_CSP),
                "ttf" | "otf" => {
                    let builder = builder.header(header::VARY, "Origin");
                    match origin.filter(|o| is_app_origin(o, cfg!(debug_assertions))) {
                        Some(o) => builder.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, o),
                        None => builder,
                    }
                }
                _ => builder,
            };
            builder.body(body)
        }
        (Err(status), _) => builder.status(status).body(empty),
        (Ok(_), None) => builder.status(StatusCode::NOT_FOUND).body(empty),
    };
    response.expect("static status and header values are valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::{tmp_leftovers, TempDir};

    /// SHA-256("abc").
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn put_asset_writes_sha256_key_and_maps_jpeg() {
        let tmp = TempDir::new("asset-put");
        let dir = tmp.0.join("presets").join("assets");
        let key = put_asset(&dir, b"abc", "jpeg").expect("put ok");
        assert_eq!(key.0, format!("{ABC}.jpg"));
        assert_eq!(fs::read(dir.join(&key.0)).unwrap(), b"abc");
        assert!(tmp_leftovers(&dir).is_empty());
    }

    #[test]
    fn concurrent_put_asset_of_same_bytes_all_succeed() {
        let tmp = TempDir::new("asset-race");
        let dir = tmp.0.join("assets");
        let bytes = vec![7u8; 64 * 1024];
        let keys: Vec<_> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..8)
                .map(|_| s.spawn(|| put_asset(&dir, &bytes, "png")))
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let key = keys[0].clone().expect("put ok");
        assert!(keys.iter().all(|k| k.as_ref() == Ok(&key)));
        assert_eq!(fs::read(dir.join(&key.0)).unwrap(), bytes);
        assert!(tmp_leftovers(&dir).is_empty());
    }

    #[test]
    fn put_asset_skips_existing_key() {
        let tmp = TempDir::new("asset-skip");
        let existing = tmp.0.join(format!("{ABC}.png"));
        fs::write(&existing, b"kept").unwrap();
        let key = put_asset(&tmp.0, b"abc", "png").expect("put ok");
        assert_eq!(key.0, format!("{ABC}.png"));
        assert_eq!(fs::read(&existing).unwrap(), b"kept");
    }

    #[test]
    fn put_asset_rejects_other_ext_and_write_failure_as_e_save() {
        let tmp = TempDir::new("asset-fail");
        let err = put_asset(&tmp.0, b"abc", "gif").expect_err("ext rejected");
        let tmp_name = tmp.0.file_name().unwrap().to_str().unwrap();
        let abs = tmp.0.display().to_string();
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", tmp_name)]));
        assert!(!format!("{err:?}").contains(&abs), "absolute path");
        assert_eq!(err.level(), log::Level::Error);
        assert!(err.cause().unwrap().starts_with("asset ext rejected"));
        assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 0);
        let blocked = tmp.0.join("assets");
        fs::write(&blocked, b"not a dir").unwrap();
        let err = put_asset(&blocked, b"abc", "png").expect_err("dir blocked");
        let rel = format!("assets/{ABC}.png");
        assert_eq!(err, AppError::new(ErrorCode::Save, &[("path", &rel)]));
        assert!(!format!("{err:?}").contains(&abs), "absolute path");
        assert_eq!(err.level(), log::Level::Error);
        assert!(err.cause().unwrap().starts_with("asset write"));
    }

    #[test]
    fn resolve_maps_each_area_to_f3_folders() {
        let data = Path::new("data");
        let key = format!("{ABC}.png");
        let ttf = format!("{ABC}.ttf");
        let in_project = format!("0123456789abcdef/{key}");
        let cases = [
            ("fonts", &ttf, "fonts"),
            ("preset", &key, "presets/assets"),
            ("tmp", &key, "tmp/assets"),
            ("project", &in_project, "projects/0123456789abcdef/assets"),
        ];
        for (area, rest, dir) in cases {
            let file = rest.rsplit('/').next().unwrap();
            let expected = data.join(dir).join(file);
            assert_eq!(resolve(data, area, rest), Some(expected), "{area}");
        }
    }

    #[test]
    fn resolve_rejects_out_of_format_requests() {
        let data = Path::new("data");
        let key = format!("{ABC}.png");
        let id = "0123456789abcdef";
        let bad = [
            ("preset", "../meta.json".to_owned()),
            ("preset", format!("../{key}")),
            ("preset", format!("%2e%2e/{key}")),
            ("preset", format!("..\\{key}")),
            ("preset", format!("{}.png", ABC.to_uppercase())),
            ("preset", format!("{ABC}.jpeg")),
            ("preset", format!("{ABC}.exe")),
            ("preset", String::new()),
            ("preset", format!("{key}/extra")),
            ("preset", format!("x/{key}")),
            ("fonts", format!("{ABC}.ttf/")),
            ("project", key.clone()),
            ("project", format!("{id}/{key}/extra")),
            ("project", format!("0123456789ABCDEF/{key}")),
            ("project", format!("0123456789abcde/{key}")),
            ("project", format!("../0123456789abcd/{key}")),
            ("project", format!("{id}/")),
            ("fonts", key.clone()),
            ("fonts", format!("{ABC}.svg")),
            ("preset", format!("{ABC}.ttf")),
            ("tmp", format!("{ABC}.otf")),
            ("project", format!("{id}/{ABC}.ttf")),
            ("builtin-fonts", "Pretendard-Regular.otf".to_owned()),
            ("", key.clone()),
            ("Preset", key.clone()),
        ];
        for (area, rest) in bad {
            assert_eq!(resolve(data, area, &rest), None, "{area}/{rest}");
        }
    }

    #[test]
    fn split_uri_accepts_localhost_and_area_host_forms() {
        let parse = |s: &str| s.parse::<Uri>().expect("uri");
        let localhost = parse("popasset://localhost/project/0123/k.png?x=1");
        assert_eq!(split_uri(&localhost), Some(("project", "0123/k.png")));
        let host = parse("popasset://builtin-fonts/Font.otf");
        assert_eq!(split_uri(&host), Some(("builtin-fonts", "Font.otf")));
        assert_eq!(split_uri(&parse("popasset://localhost/fonts")), None);
    }

    #[test]
    fn asset_response_sets_type_nosniff_and_svg_csp() {
        let png = asset_response("a.png", None, Ok(Cow::Borrowed(b"x")));
        assert_eq!(png.status(), StatusCode::OK);
        assert_eq!(png.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(png.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert!(png.headers().get(header::CONTENT_SECURITY_POLICY).is_none());
        let svg = asset_response("p/a.svg", None, Ok(Cow::Borrowed(b"<svg/>")));
        assert_eq!(svg.headers()[header::CONTENT_TYPE], "image/svg+xml");
        assert_eq!(svg.headers()[header::CONTENT_SECURITY_POLICY], SVG_CSP);
        for (name, mime) in [
            ("a.jpg", "image/jpeg"),
            ("a.ttf", "font/ttf"),
            ("a.otf", "font/otf"),
        ] {
            let res = asset_response(name, None, Ok(Cow::Borrowed(b"x")));
            assert_eq!(res.headers()[header::CONTENT_TYPE], mime, "{name}");
        }
    }

    #[test]
    fn font_response_reflects_only_app_origins() {
        let font = |name: &str, origin: Option<&str>| {
            asset_response(name, origin, Ok(Cow::Borrowed(b"x")))
        };
        let acao = header::ACCESS_CONTROL_ALLOW_ORIGIN;
        for origin in APP_ORIGINS {
            let res = font("a.otf", Some(origin));
            assert_eq!(res.headers()[acao.clone()], origin);
            assert_eq!(res.headers()[header::VARY], "Origin");
        }
        let dev = font("a.otf", Some("http://localhost:1420"));
        let dev_allowed = dev.headers().contains_key(acao.clone());
        assert_eq!(dev_allowed, cfg!(debug_assertions));
        for origin in [
            None,
            Some("https://evil.example"),
            Some("http://localhost"),
            Some("http://localhost:"),
            Some("http://localhost:1420.evil"),
            Some("tauri://localhost.evil"),
        ] {
            let res = font("a.ttf", origin);
            assert!(res.headers().get(acao.clone()).is_none(), "{origin:?}");
            assert_eq!(res.headers()[header::VARY], "Origin");
        }
        let png = font("a.png", Some("tauri://localhost"));
        assert!(png.headers().get(acao).is_none());
        assert!(png.headers().get(header::VARY).is_none());
        assert!(!is_app_origin("http://localhost:1420", false));
        assert!(is_app_origin("tauri://localhost", false));
    }

    #[test]
    fn allowed_ext_limits_fonts_and_images_by_area() {
        for (area, name, ok) in [
            ("builtin-fonts", "Font.otf", true),
            ("builtin-fonts", "Font.ttf", true),
            ("builtin-fonts", "Font.png", false),
            ("builtin-fonts", "OFL.txt", false),
            ("fonts", "a.svg", false),
            ("preset", "a.jpg", true),
            ("project", "a.ttf", false),
            ("tmp", "a.svg", true),
        ] {
            assert_eq!(allowed_ext(area, name), ok, "{area}/{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_or_dir_asset_is_404() {
        let tmp = TempDir::new("asset-link");
        let real = tmp.0.join(format!("{ABC}.png"));
        fs::write(&real, b"x").unwrap();
        let link = tmp.0.join(format!("{}.png", "0".repeat(64)));
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let dir = tmp.0.join(format!("{}.png", "1".repeat(64)));
        fs::create_dir(&dir).unwrap();
        assert_eq!(read_asset(&link), Err(StatusCode::NOT_FOUND));
        assert_eq!(read_asset(&dir), Err(StatusCode::NOT_FOUND));
        assert_eq!(read_asset(&real), Ok(Cow::Owned(b"x".to_vec())));
    }

    #[test]
    fn missing_or_unknown_asset_is_empty_404() {
        let tmp = TempDir::new("asset-missing");
        let missing = read_asset(&tmp.0.join(format!("{ABC}.png")));
        assert_eq!(missing, Err(StatusCode::NOT_FOUND));
        for res in [
            asset_response("a.png", None, missing),
            asset_response("a.gif", None, Ok(Cow::Borrowed(b"x"))),
        ] {
            assert_eq!(res.status(), StatusCode::NOT_FOUND);
            assert!(res.body().is_empty());
            assert!(res.headers().get(header::CONTENT_TYPE).is_none());
        }
    }
}
