// ai auth pkce: OAuth 로그인의 PKCE S256 verifier·challenge 와 state·nonce 난수(design/connect.md V-6, RFC 7636).
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::fmt;

/// 로그인 비밀값(verifier·state·nonce). Debug 는 값을 찍지 않는다. 로그·오류 params 에 넣지 않는다.
pub(crate) struct Secret(String);

impl Secret {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// challenge 는 인가 주소에 실려 공개되는 값이라 가리지 않는다.
#[derive(Debug)]
pub(crate) struct Pkce {
    pub(crate) verifier: Secret,
    pub(crate) challenge: String,
}

/// verifier 32바이트 난수 → base64url 43자, challenge = base64url(SHA-256(verifier)).
pub(crate) fn pkce() -> Result<Pkce, getrandom::Error> {
    let verifier = random::<32>()?;
    let challenge = challenge(verifier.as_str());
    Ok(Pkce {
        verifier,
        challenge,
    })
}

/// 16바이트 난수 → base64url 22자.
pub(crate) fn state() -> Result<Secret, getrandom::Error> {
    random::<16>()
}

/// 16바이트 난수 → base64url 22자.
pub(crate) fn nonce() -> Result<Secret, getrandom::Error> {
    random::<16>()
}

/// 콜백 state 검사. 내용 비교는 상수 시간(길이는 고정 22자라 감추지 않는다).
pub(crate) fn state_matches(expected: &Secret, got: &str) -> bool {
    ct_eq(expected.0.as_bytes(), got.as_bytes())
}

/// 내용 상수 시간 비교(길이는 감추지 않는다). state·ID 토큰 nonce 가 같이 쓴다.
pub(crate) fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn random<const N: usize>() -> Result<Secret, getrandom::Error> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes)?;
    Ok(Secret(URL_SAFE_NO_PAD.encode(bytes)))
}

#[cfg(test)]
#[path = "pkce_tests.rs"]
mod tests;
