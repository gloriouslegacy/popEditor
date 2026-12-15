// ai auth jwt: ChatGPT ID 토큰(JWT RS256) 검증 — JWKS 서명·iss·aud·exp·nonce(design/connect.md V-6). 네트워크 없는 순수 함수.
use super::pkce::ct_eq;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use popeditor_core::limits;
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::fmt;

/// exp 검사의 시계 오차 허용(초).
const CLOCK_SKEW_SECS: i64 = 60;

/// 호출자가 E_LOGIN 으로 번역한다. 토큰·nonce 원문을 싣지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JwtFail {
    TooLarge,
    BadFormat,
    BadAlg,
    UnknownKey,
    BadSignature,
    BadIssuer,
    BadAudience,
    Expired,
    BadNonce,
}

/// 공개키만 담는다(비밀값 아님).
#[derive(Debug)]
struct Key {
    kid: String,
    n: Vec<u8>,
    e: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct Jwks(Vec<Key>);

impl Jwks {
    /// `keys[]` 중 서명용 RSA 키(kid·n·e 있음)만 남긴다. 다른 종류·깨진 키는 건너뛰고, kid 가 겹치면 거부.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Jwks, JwtFail> {
        if bytes.len() > limits::get().jwks_max_bytes {
            return Err(JwtFail::TooLarge);
        }
        let doc: Value = serde_json::from_slice(bytes).map_err(|_| JwtFail::BadFormat)?;
        let raw = doc
            .get("keys")
            .and_then(Value::as_array)
            .ok_or(JwtFail::BadFormat)?;
        if raw.len() > limits::get().jwks_max_keys {
            return Err(JwtFail::TooLarge);
        }
        let mut keys: Vec<Key> = Vec::new();
        for key in raw.iter().filter_map(rsa_key) {
            if keys.iter().any(|k| k.kid == key.kid) {
                return Err(JwtFail::BadFormat);
            }
            keys.push(key);
        }
        Ok(Jwks(keys))
    }

    fn verify(&self, kid: Option<String>, signed: &[u8], sig: &str) -> Result<(), JwtFail> {
        let key = kid
            .and_then(|kid| self.0.iter().find(|k| k.kid == kid))
            .ok_or(JwtFail::UnknownKey)?;
        let sig = b64(sig).ok_or(JwtFail::BadFormat)?;
        let public = RsaPublicKeyComponents {
            n: &key.n,
            e: &key.e,
        };
        public
            .verify(&RSA_PKCS1_2048_8192_SHA256, signed, &sig)
            .map_err(|_| JwtFail::BadSignature)
    }
}

fn rsa_key(v: &Value) -> Option<Key> {
    let s = |name: &str| v.get(name).and_then(Value::as_str);
    if s("kty")? != "RSA"
        || s("use").is_some_and(|u| u != "sig")
        || s("alg").is_some_and(|a| a != "RS256")
    {
        return None;
    }
    Some(Key {
        kid: s("kid")?.to_owned(),
        n: b64(s("n")?)?,
        e: b64(s("e")?)?,
    })
}

/// 기대값. issuer 는 discovery 의 issuer, audience 는 발급 client id, now 는 유닉스 초.
pub(crate) struct Expect<'a> {
    pub(crate) issuer: &'a str,
    pub(crate) audience: &'a str,
    pub(crate) nonce: &'a str,
    pub(crate) now: i64,
}

/// 검증을 통과한 토큰의 필요한 칸만. 계정 종류 claim 은 [모름 — P30 실측].
pub(crate) struct Claims {
    pub(crate) sub: Option<String>,
    pub(crate) email: Option<String>,
}

impl fmt::Debug for Claims {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Claims(..)")
    }
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
    crit: Option<Value>,
}

#[derive(Deserialize)]
struct Payload {
    iss: String,
    aud: Aud,
    azp: Option<String>,
    exp: i64,
    nonce: Option<String>,
    sub: Option<String>,
    email: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Aud {
    One(String),
    Many(Vec<String>),
}

/// 순서: 빈 기대값 → 크기 → 형식 → alg(RS256 만) → kid → 서명 → iss → aud(·azp) → exp → nonce. claims 는 서명이 맞은 뒤에만 읽는다.
pub(crate) fn verify_id_token(
    token: &str,
    jwks: &Jwks,
    expect: &Expect<'_>,
) -> Result<Claims, JwtFail> {
    if [expect.issuer, expect.audience, expect.nonce].contains(&"") {
        return Err(JwtFail::BadFormat);
    }
    if token.len() > limits::get().id_token_max_bytes {
        return Err(JwtFail::TooLarge);
    }
    let mut parts = token.split('.');
    let (Some(h), Some(p), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(JwtFail::BadFormat);
    };
    let header: Header = json(h)?;
    if header.alg != "RS256" {
        return Err(JwtFail::BadAlg);
    }
    // 이해하지 못하는 확장(crit)이 있으면 RFC 7515 대로 거부한다.
    if header.crit.is_some() {
        return Err(JwtFail::BadFormat);
    }
    let signed = &token[..h.len() + 1 + p.len()];
    jwks.verify(header.kid, signed.as_bytes(), s)?;
    check_claims(json(p)?, expect)
}

fn check_claims(c: Payload, expect: &Expect<'_>) -> Result<Claims, JwtFail> {
    if c.iss != expect.issuer {
        return Err(JwtFail::BadIssuer);
    }
    let aud_ok = match &c.aud {
        Aud::One(a) => a == expect.audience,
        // OIDC Core 3.1.3.7: audience 가 여럿이면 azp 가 우리 client id 여야 한다.
        Aud::Many(list) => {
            list.iter().any(|a| a == expect.audience)
                && (list.len() < 2 || c.azp.as_deref() == Some(expect.audience))
        }
    };
    if !aud_ok {
        return Err(JwtFail::BadAudience);
    }
    if expect.now >= c.exp.saturating_add(CLOCK_SKEW_SECS) {
        return Err(JwtFail::Expired);
    }
    if !c
        .nonce
        .is_some_and(|n| ct_eq(n.as_bytes(), expect.nonce.as_bytes()))
    {
        return Err(JwtFail::BadNonce);
    }
    Ok(Claims {
        sub: c.sub,
        email: c.email,
    })
}

fn json<T: DeserializeOwned>(part: &str) -> Result<T, JwtFail> {
    serde_json::from_slice(&b64(part).ok_or(JwtFail::BadFormat)?).map_err(|_| JwtFail::BadFormat)
}

/// 패딩·남는 비트가 있으면 실패(base64url 엄격).
fn b64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).ok()
}

#[cfg(test)]
#[path = "jwt_tests.rs"]
mod tests;
