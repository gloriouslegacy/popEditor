//! fonts::pc: OS 폰트 폴더를 훑어 PC 폰트 목록을 만든다(명세 F20, 구조안 s8 §4-3·§4-4).
//! 헤더 읽기는 render `font_scan`, 여기는 폴더 훑기·파일 열기·거르기·정렬·세션 메모리.
//! 무거운 동기 일이라 호출자가 spawn_blocking 으로 부른다.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use popeditor_core::limits::Limits;
use popeditor_render::font_scan::{scan_faces, Broken, FaceSummary, Skip};
use sha2::{Digest, Sha256};

use crate::platform;

#[path = "pc_walk.rs"]
mod walk;

/// 파일 하나에서 읽는 바이트 총량 상한 — TTC face 들이 같은 큰 테이블을 거듭 가리키는 증폭을 막는다.
/// 파서 방어 상수라 limits.json 값이 아니다. 넘으면 그 파일 전체를 건너뛴다.
const MAX_READ_PER_FILE: u64 = 16 << 20;

/// 한 번 훑기의 방어 상한 — 파서 방어 상수라 limits.json 값이 아니다(메인 결정). 넘으면 그 자리에서 멈추고
/// 그때까지 모은 목록을 돌려준다. 시험은 작은 값을 넣는다.
struct Caps {
    /// read_dir 로 본 항목(파일·폴더·기타) 총수.
    entries: usize,
    /// 읽은 폴더 수.
    dirs: usize,
    /// 모든 파일에서 읽는 바이트 총량.
    read_bytes: u64,
    time: Duration,
}

const CAPS: Caps = Caps {
    entries: 200_000,
    dirs: 20_000,
    read_bytes: 256 << 20,
    time: Duration::from_secs(20),
};

/// 도는 훑기를 기다리는 상한(시간 상한 + 여유). 훑기가 멈춘 읽기(네트워크 마운트)에 걸려도 뒤 호출은 여기서 풀린다.
const WAIT_CAP: Duration = Duration::from_secs(CAPS.time.as_secs() + 5);

/// 이 이유가 하나라도 있으면 훑기 한 줄을 WARN 으로(건너뛰거나 멈추고 모은 목록을 돌려줌 = 자동 복구).
const FAILURES: [&str; 8] = [
    "dir_unreadable",
    "unreadable",
    "broken",
    "file_budget",
    "read_budget",
    "files_cap",
    "entries_cap",
    "time_cap",
];

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PcFont {
    /// 실제 경로 + face 번호의 sha256 앞 16hex. 화면에는 경로 대신 이것만 보낸다.
    pub(crate) id: String,
    pub(crate) family: String,
    pub(crate) weight: u16,
    pub(crate) hangul: bool,
    pub(crate) variable: bool,
    /// 복사용 내부 정보(실제 경로·모음 안 번호) — 화면으로 보내지 않는다.
    pub(crate) path: PathBuf,
    pub(crate) face: u32,
}

/// path 는 빼고 보인다 — 로그·오류 문자열로 경로가 새지 않게.
impl fmt::Debug for PcFont {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PcFont")
            .field("id", &self.id)
            .field("family", &self.family)
            .field("weight", &self.weight)
            .field("hangul", &self.hangul)
            .field("variable", &self.variable)
            .field("face", &self.face)
            .finish_non_exhaustive()
    }
}

/// 마지막으로 훑은 목록(세션 메모리, id → 경로 찾기용). 동시에 불러도 훑기는 하나만 돈다.
pub(crate) struct PcFonts {
    state: Mutex<Flight>,
    done: Condvar,
    scan: Box<dyn Fn() -> Vec<PcFont> + Send + Sync>,
    /// 운영은 `WAIT_CAP`, 시험은 짧은 값.
    wait_cap: Duration,
}

#[derive(Default)]
struct Flight {
    last: Arc<Vec<PcFont>>,
    running: bool,
    /// 끝난 훑기 수. 기다리는 쪽이 자기가 본 훑기가 끝났는지 가린다.
    finished: u64,
}

impl PcFonts {
    pub(crate) fn new() -> Self {
        Self::with_scan(|| scan(&platform::font_dirs()))
    }

    pub(super) fn with_scan(scan: impl Fn() -> Vec<PcFont> + Send + Sync + 'static) -> Self {
        Self {
            state: Mutex::default(),
            done: Condvar::new(),
            scan: Box::new(scan),
            wait_cap: WAIT_CAP,
        }
    }

    /// 새로 훑는다(폰트 고르기를 열 때마다·새로 고침, F20). 이미 도는 훑기가 있으면 그 결과를 기다려 돌려준다.
    /// 기다림이 `wait_cap` 을 넘으면 마지막 목록(없으면 빈 목록)을 돌려주고, 도는 훑기는 그대로 둔다.
    pub(crate) fn refresh(&self) -> Arc<Vec<PcFont>> {
        let mut state = self.lock();
        if state.running {
            let seen = state.finished;
            let (state, waited) = self
                .done
                .wait_timeout_while(state, self.wait_cap, |s| s.finished == seen)
                .unwrap_or_else(PoisonError::into_inner);
            if waited.timed_out() {
                let (faces, ms) = (state.last.len(), self.wait_cap.as_millis());
                log::warn!(target: "fonts", "pc scan wait_cap=1 faces={faces} waited_ms={ms}");
            }
            return Arc::clone(&state.last);
        }
        state.running = true;
        drop(state);
        let _landing = Landing(self);
        let list = Arc::new((self.scan)());
        self.lock().last = Arc::clone(&list);
        list
    }

    /// 마지막 목록에서 id 로 찾는다(복사 명령이 경로를 얻는 곳).
    pub(crate) fn find(&self, id: &str) -> Option<PcFont> {
        self.lock().last.iter().find(|f| f.id == id).cloned()
    }

    fn lock(&self) -> MutexGuard<'_, Flight> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 훑기가 끝나거나 패닉해도 running 을 풀고 기다리는 쪽을 깨운다(패닉이면 앞 목록을 받는다).
struct Landing<'a>(&'a PcFonts);

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.running = false;
        state.finished += 1;
        self.0.done.notify_all();
    }
}

/// `dirs` 를 훑어 목록을 만든다: 한글 되는 것 위, 그 안 패밀리 이름순(대소문자 무시)·굵기순.
/// 같은 (패밀리, 굵기) 는 훑은 순서로 처음 것 하나. 못 읽는 폴더·파일·손상 face 는 건너뛰고 이유별 개수만 로그에.
pub(crate) fn scan(dirs: &[PathBuf]) -> Vec<PcFont> {
    scan_with(dirs, &CAPS).0
}

fn scan_with(dirs: &[PathBuf], caps: &Caps) -> (Vec<PcFont>, Tally) {
    let limits = popeditor_core::limits::get();
    let mut run = Run {
        caps,
        started: Instant::now(),
        read: 0,
        tally: Tally::default(),
    };
    let files = walk::walk(dirs, limits, &mut run);
    let mut seen = HashSet::new();
    let mut list = Vec::new();
    for path in &files {
        if run.out_of_time() {
            break;
        }
        for font in read_file(path, limits, &mut run) {
            if seen.insert((font.family.clone(), font.weight)) {
                list.push(font);
            } else {
                run.tally.add("same_face");
            }
        }
        if run.read > caps.read_bytes {
            break;
        }
    }
    list.sort_by_cached_key(|f| (!f.hangul, f.family.to_lowercase(), f.weight));
    run.tally.log(list.len(), files.len(), run.started);
    (list, run.tally)
}

/// 훑기 한 번의 진행: 상한·시작 시각·읽은 바이트 총량·건너뛴 이유.
struct Run<'a> {
    caps: &'a Caps,
    started: Instant,
    read: u64,
    tally: Tally,
}

impl Run<'_> {
    /// 경과 시간이 상한에 닿았으면 `time_cap` 을 한 번만 세고 true.
    fn out_of_time(&mut self) -> bool {
        let over = self.started.elapsed() >= self.caps.time;
        if over {
            self.tally.0.insert("time_cap", 1);
        }
        over
    }
}

/// 파일 하나의 쓸 수 있는 face. 먼저 열고 그 핸들로 일반 파일·크기를 본다(확인과 열기 사이 바꿔치기 방지).
/// 크기 상한을 넘으면 읽지 않고, 파일 하나의 읽기 상한이나 훑기 전체 읽기 예산(`run.read`)을 넘으면 파일 전체를 뺀다.
fn read_file(path: &Path, limits: &Limits, run: &mut Run) -> Vec<PcFont> {
    let Ok(mut file) = platform::open_font_file(path) else {
        run.tally.add("unreadable");
        return Vec::new();
    };
    let len = match file.metadata() {
        Ok(m) if m.is_file() => m.len(),
        other => {
            run.tally.add(if other.is_ok() {
                "not_file"
            } else {
                "unreadable"
            });
            return Vec::new();
        }
    };
    if len > limits.font_file_max_bytes as u64 {
        run.tally.add("too_big");
        return Vec::new();
    }
    let (mut used, mut over) = (0u64, false);
    let (total, budget) = (&mut run.read, run.caps.read_bytes);
    let max_faces = u32::try_from(limits.ttc_faces_max).unwrap_or(u32::MAX);
    let faces = scan_faces(len, max_faces, |at, n| {
        used = used.saturating_add(n as u64);
        *total = total.saturating_add(n as u64);
        over |= used > MAX_READ_PER_FILE || *total > budget;
        if over {
            return None;
        }
        read_at(&mut file, at, n).ok()
    });
    if over {
        let total_over = run.read > run.caps.read_bytes;
        run.tally.add(if total_over {
            "read_budget"
        } else {
            "file_budget"
        });
        return Vec::new();
    }
    faces
        .into_iter()
        .filter_map(|face| usable(path, face, &mut run.tally))
        .collect()
}

/// 손상·뺄 이유가 있는 face 는 이유만 세고 None.
fn usable(path: &Path, face: Result<FaceSummary, Broken>, tally: &mut Tally) -> Option<PcFont> {
    let Ok(face) = face else {
        tally.add("broken");
        return None;
    };
    if let Some(skip) = face.skip {
        tally.add(skip_key(skip));
        return None;
    }
    Some(PcFont {
        id: id_of(path, face.index),
        family: face.family,
        weight: face.weight,
        hangul: face.hangul,
        variable: face.variable,
        path: path.to_path_buf(),
        face: face.index,
    })
}

fn read_at(file: &mut File, at: u64, n: usize) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(at))?;
    let mut buf = vec![0; n];
    file.read_exact(&mut buf)?;
    Ok(buf)
}

fn skip_key(skip: Skip) -> &'static str {
    match skip {
        Skip::Restricted => "restricted",
        Skip::BitmapOnly => "bitmap_only",
        Skip::NoSubset => "no_subset",
        Skip::FsTypeUnknown => "fs_type_unknown",
        Skip::Italic => "italic",
    }
}

/// 경로는 NUL 을 담지 못하므로 경로 바이트 + NUL + 번호는 겹치지 않는다.
fn id_of(path: &Path, face: u32) -> String {
    Sha256::new()
        .chain_update(path.as_os_str().as_encoded_bytes())
        .chain_update([0])
        .chain_update(face.to_be_bytes())
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// 건너뛴 이유별 개수 — 로그에는 이것만(경로·이름 금지).
#[derive(Default)]
struct Tally(BTreeMap<&'static str, u32>);

impl Tally {
    fn add(&mut self, why: &'static str) {
        *self.0.entry(why).or_default() += 1;
    }

    fn log(&self, faces: usize, files: usize, started: Instant) {
        let failed = FAILURES.iter().any(|k| self.0.contains_key(k));
        let level = if failed {
            log::Level::Warn
        } else {
            log::Level::Debug
        };
        let skipped: Vec<String> = self.0.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let ms = started.elapsed().as_millis();
        log::log!(target: "fonts", level, "pc scan faces={faces} files={files} elapsed_ms={ms} skipped=[{}]", skipped.join(" "));
    }
}

#[cfg(test)]
#[path = "pc_tests.rs"]
mod tests;
