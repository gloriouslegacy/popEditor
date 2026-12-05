// ai 작업 폴더: CLI 실행 한 번(상태 확인·생성)의 임시 작업 폴더(s4-structure §1-1 workdir).
use std::path::{Path, PathBuf};

/// `temp_dir()` 아래 난수 이름을 `create_dir` 로 새로 만든다(이미 있는 경로·링크는 쓰지 않음). drop 때 지운다.
// shortcut: Unix 권한을 0700 으로 좁히지 않는다(OS 분기는 platform 만), CLI 가 이 폴더에 민감한 파일을 쓰는 게
// 확인되면 platform 에 비공개 폴더 생성 함수를 더한다.
pub(super) struct WorkDir(PathBuf);

impl WorkDir {
    pub(super) fn create() -> std::io::Result<Self> {
        let n = getrandom::u64().map_err(|e| std::io::Error::other(e.to_string()))?;
        let path = std::env::temp_dir().join(format!("popeditor-ai-{n:016x}"));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            log::warn!(target: "ai", "work dir remove failed path={:?} error={e}", self.0);
        }
    }
}
