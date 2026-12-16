//! popEditor 저장 형식·도메인 규칙(design-format.md F1~F6). tauri·파일·시계·난수에 의존하지 않는다.

mod ai_wire;
mod apply_ops;
pub mod asset_key;
mod brand;
mod conform;
mod design;
mod diff;
mod edit_wire;
mod export_names;
pub mod filename;
mod from_ai;
mod history;
pub mod limits;
pub mod migrate;
mod preset;
mod project;
mod refit;
mod template;
mod validate;
mod validate_design;
mod warnings;

pub use ai_wire::{extract_json, parse_wire, WireDesign, WireDesigns, WireError};
pub use apply_ops::{apply_ops, OpsApplied};
pub use brand::apply_brand;
pub use conform::{conform, layout_differs, ConformError};
pub use design::{
    Align, Canvas, Design, Element, ElementKind, Fit, FontRef, Geom, ImageProps, Role, ShapeProps,
    Stroke, TextProps,
};
pub use diff::{summarize_diff, BoxPos, BoxSize, DesignChange, DesignChangeKind};
pub use edit_wire::{parse_ops, EditWireError, WireOps};
pub use export_names::{export_names, ExportFile};
pub use from_ai::{from_ai, AiFixes};
pub use history::{
    normalize_chat_entry, push_entry, undo_canvas_differs, validate_chat_entry, ChatEntry,
    ChatFile, ChatProvider, ChatResult, UndoFile,
};
pub use preset::{
    copy_name, normalize_preset, Brand, ColorSpace, Grid, LogoAnchor, OutputFormat, Preset,
    RequiredTextPlacement, SafeMargin,
};
pub use project::{normalize_project, AssetInfo, ProjectMeta};
pub use refit::refit;
pub use template::{fit_to, from_design, normalize_template, Placeholders, Template};
pub use validate::{
    preset_warnings, validate_file_safe_name, validate_preset, validate_preset_name_unique,
    Invalid, InvalidKind, Warning,
};
pub use validate_design::validate_design;
pub use warnings::{design_warnings, DesignWarning};

/// TS 타입 생성(design-format.md F1). 생성물이 커밋본과 다르면 다시 쓰고 실패한다 —
/// 로컬에서는 갱신본을 커밋하면 되고, CI 에서는 낡은 생성물이 커밋된 것을 잡는다.
#[cfg(test)]
mod ts_gen {
    use super::*;
    use std::path::Path;
    use ts_rs::{Config, TS};

    const GEN_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../src/domain/gen");
    const HEADER: &str =
        "// 생성물 — 손으로 고치지 않음(`cargo test -p popeditor-core` 로 갱신).\n";

    /// 다르면 파일을 다시 쓰고 그 경로를 `stale` 에 넣는다. Windows checkout 의 CRLF 는 같은 것으로 본다.
    fn sync<T: TS + 'static>(stale: &mut Vec<String>) {
        let want = HEADER.to_string() + &T::export_to_string(&Config::new()).unwrap();
        let file = T::output_path().unwrap();
        let path = Path::new(GEN_DIR).join(&file);
        let have = std::fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n"));
        if have.ok().as_deref() != Some(want.as_str()) {
            std::fs::create_dir_all(GEN_DIR).unwrap();
            std::fs::write(&path, want).unwrap();
            stale.push(file.display().to_string());
        }
    }

    #[test]
    fn ts_bindings_are_up_to_date() {
        let mut stale = Vec::new();
        let s = &mut stale;
        sync::<Design>(s);
        sync::<Canvas>(s);
        sync::<Element>(s);
        sync::<ElementKind>(s);
        sync::<Role>(s);
        sync::<TextProps>(s);
        sync::<FontRef>(s);
        sync::<Align>(s);
        sync::<ImageProps>(s);
        sync::<Fit>(s);
        sync::<ShapeProps>(s);
        sync::<Geom>(s);
        sync::<Stroke>(s);
        sync::<Preset>(s);
        sync::<Grid>(s);
        sync::<OutputFormat>(s);
        sync::<ColorSpace>(s);
        sync::<Brand>(s);
        sync::<RequiredTextPlacement>(s);
        sync::<SafeMargin>(s);
        sync::<LogoAnchor>(s);
        sync::<Template>(s);
        sync::<ProjectMeta>(s);
        sync::<AssetInfo>(s);
        sync::<DesignWarning>(s);
        sync::<ChatFile>(s);
        sync::<ChatEntry>(s);
        sync::<ChatProvider>(s);
        sync::<ChatResult>(s);
        sync::<DesignChange>(s);
        sync::<DesignChangeKind>(s);
        sync::<BoxPos>(s);
        sync::<BoxSize>(s);
        assert!(
            stale.is_empty(),
            "TS 생성물을 갱신했다 — 커밋하라: {stale:?}"
        );
    }
}
