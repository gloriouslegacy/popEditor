// spec F12 로그인 줄(PKCE S256·state·nonce 검증) · connect.md V-6.
use super::*;

fn is_base64url(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// RFC 7636 부록 B 벡터.
#[test]
fn challenge_matches_rfc7636_vector() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn verifier_is_43_base64url_chars_and_differs_each_call() {
    let a = pkce().unwrap();
    let b = pkce().unwrap();
    for p in [&a, &b] {
        assert_eq!(p.verifier.as_str().len(), 43);
        assert!(is_base64url(p.verifier.as_str()));
        assert_eq!(p.challenge, challenge(p.verifier.as_str()));
    }
    assert_ne!(a.verifier.as_str(), b.verifier.as_str());
}

#[test]
fn state_and_nonce_are_22_base64url_chars_and_differ() {
    let values = [state(), state(), nonce(), nonce()].map(Result::unwrap);
    for v in &values {
        assert_eq!(v.as_str().len(), 22);
        assert!(is_base64url(v.as_str()));
    }
    for (i, a) in values.iter().enumerate() {
        for b in &values[i + 1..] {
            assert_ne!(a.as_str(), b.as_str());
        }
    }
}

#[test]
fn debug_hides_secret_values() {
    let p = pkce().unwrap();
    let s = state().unwrap();
    let shown = format!("{p:?} {s:?}");
    assert!(!shown.contains(p.verifier.as_str()));
    assert!(!shown.contains(s.as_str()));
    assert!(shown.contains(&p.challenge));
}

#[test]
fn state_matches_equal_different_and_other_length() {
    let s = state().unwrap();
    assert!(state_matches(&s, s.as_str()));
    let mut changed = s.as_str().to_owned();
    let last = if changed.ends_with('A') { "B" } else { "A" };
    changed.replace_range(21.., last);
    assert!(!state_matches(&s, &changed));
    assert!(!state_matches(&s, &s.as_str()[..21]));
    assert!(!state_matches(&s, &format!("{}A", s.as_str())));
    assert!(!state_matches(&s, ""));
}
