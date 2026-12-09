// platform(Windows) 자격 증명: Windows 자격 증명 관리자(CredWriteW/CredReadW/CredDeleteW).
// mod.rs 가 `#[cfg(windows)]` 로 고른다. 시그니처·설명은 mod.rs.
// 비밀은 로그·오류 메시지에 넣지 않는다(오류는 OS 코드만, 로그는 대상 이름만).

use super::CredStatus;
use std::io;
use windows_sys::Win32::Foundation::ERROR_NOT_FOUND;
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_MAX_CREDENTIAL_BLOB_SIZE,
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// 없는 항목(ERROR_NOT_FOUND)이면 None, 그 밖의 OS 오류는 Some(오류).
fn last_error_unless_not_found() -> Option<io::Error> {
    let e = io::Error::last_os_error();
    (e.raw_os_error() != Some(ERROR_NOT_FOUND as i32)).then_some(e)
}

/// 비밀 사본을 0 으로 덮는다. `write_volatile` 이라 "곧 버려질 버퍼 쓰기"로 보고 최적화가 지우지 않는다.
fn wipe<T: Copy + Default>(buf: &mut [T]) {
    for x in buf {
        // SAFETY: x 는 살아 있는 슬라이스 원소의 유일한 &mut 라 정렬·유효한 쓰기 대상이다.
        unsafe { std::ptr::write_volatile(x, T::default()) };
    }
}

pub(super) fn cred_write(target: &str, secret: &str) -> io::Result<()> {
    let mut blob: Vec<u8> = secret.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let result = write_blob(target, &mut blob);
    wipe(&mut blob);
    result
}

fn write_blob(target: &str, blob: &mut [u8]) -> io::Result<()> {
    if blob.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("credential blob too large max={CRED_MAX_CREDENTIAL_BLOB_SIZE}"),
        ));
    }
    let mut name = wide(target);
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: `cred` 의 TargetName(NUL 로 끝나는 UTF-16)·CredentialBlob(길이 = CredentialBlobSize)은
    // 위 지역 Vec 을 가리키고 호출이 끝날 때까지 살아 있다. 나머지 포인터 칸은 null(속성 0개).
    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    log::debug!(target: "platform", "credential written target={target:?}");
    Ok(())
}

pub(super) fn cred_read(target: &str) -> io::Result<Option<String>> {
    let name = wide(target);
    let mut raw: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: name 은 NUL 로 끝나는 UTF-16 이고 호출 동안 살아 있다. raw 는 출력 칸(성공 때만 채워짐).
    let ok = unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) };
    if ok == 0 {
        return last_error_unless_not_found().map_or(Ok(None), Err);
    }
    // SAFETY: 성공한 CredReadW 의 raw 는 CredFree 전까지 유효한 CREDENTIALW 이고, CredentialBlob 은
    // CredentialBlobSize 바이트를 가리킨다(0 이면 null 일 수 있어 빈 조각으로 본다). 조각은 CredFree 전에만 쓴다.
    let decoded = unsafe {
        let cred = &*raw;
        let bytes = if cred.CredentialBlob.is_null() {
            &[][..]
        } else {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
        };
        decode_utf16_le(bytes)
    };
    // SAFETY: raw 는 CredReadW 가 할당한 버퍼이고 여기서 한 번만 해제한다. 이후 raw 를 쓰지 않는다.
    unsafe { CredFree(raw.cast()) };
    log::debug!(target: "platform", "credential read target={target:?}");
    decoded.map(Some)
}

/// UTF-16 LE 바이트를 문자열로. 홀수 길이·잘못된 서로게이트는 InvalidData(내용은 오류에 넣지 않는다).
fn decode_utf16_le(bytes: &[u8]) -> io::Result<String> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "credential blob is not UTF-16");
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(invalid());
    }
    let mut units: Vec<u16> = pairs.iter().map(|&b| u16::from_le_bytes(b)).collect();
    let decoded = String::from_utf16(&units).map_err(|_| invalid());
    wipe(&mut units);
    decoded
}

pub(super) fn cred_delete(target: &str) -> io::Result<()> {
    let name = wide(target);
    // SAFETY: name 은 NUL 로 끝나는 UTF-16 이고 호출 동안 살아 있다.
    let ok = unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) };
    if ok == 0 {
        return last_error_unless_not_found().map_or(Ok(()), Err);
    }
    log::debug!(target: "platform", "credential deleted target={target:?}");
    Ok(())
}

pub(super) fn cred_status(target: &str) -> io::Result<CredStatus> {
    Ok(match cred_read(target)? {
        Some(_) => CredStatus::Readable,
        None => CredStatus::Missing,
    })
}

/// 로그인한 사용자에게 늘 열려 있어 할 일이 없다.
pub(super) fn cred_unlock() -> io::Result<bool> {
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::platform::{cred_delete, cred_read, cred_write};

    /// 테스트가 어디서 끝나든(패닉 포함) 실제 자격 증명 관리자에 항목을 남기지 않는다.
    struct DeleteOnDrop(String);

    impl Drop for DeleteOnDrop {
        fn drop(&mut self) {
            if let Err(e) = cred_delete(&self.0) {
                eprintln!("credential cleanup failed target={:?} err={e}", self.0);
            }
        }
    }

    #[test]
    fn real_credential_manager_round_trip() {
        let n = getrandom::u64().expect("random");
        let guard = DeleteOnDrop(format!("popeditor-test-{n:016x}:k"));
        let t = guard.0.as_str();

        cred_write(t, "sk-first").expect("write");
        assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-first"));
        cred_write(t, "sk-second").expect("overwrite");
        assert_eq!(cred_read(t).expect("read").as_deref(), Some("sk-second"));
        cred_delete(t).expect("delete");
        assert_eq!(cred_read(t).expect("read"), None);
        cred_delete(t).expect("delete missing is ok");

        let err = cred_write(t, &"a".repeat(1281)).expect_err("2562 bytes > 2560");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
        assert!(!err.to_string().contains("2562"), "{err}");
        assert_eq!(cred_read(t).expect("read"), None);
    }
}
