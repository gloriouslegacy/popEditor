// spec F12 ChatGPT 로그인 줄(ID 토큰 검증 실패 → 저장 없음) · connect.md V-6.
// 벡터: 테스트용 RSA 2048 키를 메모리에서 만들어 서명만 하고 버렸다(개인키는 어디에도 없음).
use super::*;

const N: &str = "0c5kcEceeDW73bM8Qt337B0GQ7IdQ8yyZtwbwLZ5zhLHwVjd_W6iaWurcXud4x2OZBWKOPmFxF-zZ6dIRkrO_jOigTAPUe-LqngFbcxErdwbsNtFTCD_3p--Q08jzZlXkgWSOwMOMdZ4Zz8hJ1hNifQoqZndGO80mZa5wXRFon4RGN4rCBGBbIyC8k8VQiuLMrJvyM9W7Fql6wpa-YPvSJV8IOuMGGtoSDlT8boKVwCb-L_PC9ZAi5FmIW2m3wRLBSFcLH7jo6n4yn2UF9mx91C0VzWKn1uoBI0x4YdCYyS40S9FEfJkRVr4gqKJkQdSZJktoHew_hcccVIuKDTf_w";
/// 헤더 {"alg":"RS256","kid":"k1","typ":"JWT"}, iss https://auth.openai.com, aud "app_test",
/// exp 1900000000, nonce "n0nce-test-value-22chr", sub "user-1", email "a@example.com".
const GOOD: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImV4cCI6MTkwMDAwMDAwMCwibm9uY2UiOiJuMG5jZS10ZXN0LXZhbHVlLTIyY2hyIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiYXVkIjoiYXBwX3Rlc3QifQ.aqgNPoMrVCo9qjV0f2oWXjDGUZFf6paWrttjBlap2pel_oH73-d0oXzefJ2vzvqhxKKo65Cwmh4c7ncNVyYWc4yw8AQYaeoVXhzevsoioC-lTrGJZ523VGcTEPxsDapk_BZ4go25InHfagSfeCHmtS1T6wfXe8JHGBh6I8vpznOO1R9wcAk57auDJbc6JP6_ubu0XWqSrEcHpgL-IIcQs7a0bGmCqDn9x-h0AQDcsW1-3Ms3J0JZ3r4ex_g6S6a1euNv6ngMih-CccrtRuEHbdNKoBj3V8OUtpGiBxIJhBkBnZEvkIAFLFwZnUFGAnfmKAAnS8mqo-vazbUGXW7MFw";
/// GOOD 과 같고 aud 만 ["other","app_test"], azp 없음.
const AUD_LIST: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImV4cCI6MTkwMDAwMDAwMCwibm9uY2UiOiJuMG5jZS10ZXN0LXZhbHVlLTIyY2hyIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiYXVkIjpbIm90aGVyIiwiYXBwX3Rlc3QiXX0.AnlWW2tkeM5ZaVlw1C2bD0RnZZEiujI2Ye6ji0BM11hApWHqZqKLc-ZwmFElbvuEK5pRTPGN8HVBCei996TAiH0hZDv1OYoJV97wf2r7yEggmVcB0DHOkhVJ9sd3AUtVzyVXbKvbpFeskmWA8YPC3jZHXRVvC_K4AfFlwmjuU-jHhPWyRfFGmPSczPAFY4KEPm0oBiZb3xSo2i5Bow64aBoEDo8wBukYVbUifM7cz0keFkGPQ0HUUIh_44bz_yzlczlb4DjMG6x21eh8Z9I9-P9eqzwfAX9anzZ8zH53PH5JdVzfhQi_30NBvwiqzeStflrxPYDRy1QpB_UKkrG5Tw";
/// aud ["app_test"].
const AUD_ONE: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImV4cCI6MTkwMDAwMDAwMCwibm9uY2UiOiJuMG5jZS10ZXN0LXZhbHVlLTIyY2hyIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiYXVkIjpbImFwcF90ZXN0Il19.VLLCeL9lzFho_TCaLli21kJ24belVWmE851x4yFrCBWDxr1Bf-yLFlNGEOVtBpM_vtY1qYgOHBNqnO95zQ2RV81NsxXQN0gpwUaNuImibb-oGqbG9mBA3_zZ9Ef6Ys89T1fBNL7q3MbYtYcNRDbAMIVFHRHckzxXudG670SB9RopSasfHb7HO0vGskf2-0xPGRsS0JV8X0j-tVHC1sehNqZBg7nTkbrMt_8H6KCHIxDk8qNm-eqOM6voHrHmXpgKL3u4Q74Iyq9owQ71F9Zh7vjmcAceghbR1IhOjAAELzxC8X6vdmVV3Skj8Qn2Eb7hmsjWEfI43-OXf1-HCaYPJQ";
/// AUD_LIST + azp "app_test".
const AZP_OK: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImV4cCI6MTkwMDAwMDAwMCwibm9uY2UiOiJuMG5jZS10ZXN0LXZhbHVlLTIyY2hyIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiYXVkIjpbIm90aGVyIiwiYXBwX3Rlc3QiXSwiYXpwIjoiYXBwX3Rlc3QifQ.qz3qBwYOISNolGDQnwxBYTcRjRPRlp4g2LOnFp0rCAX4ywi2xxGsjdaqa8loSwOHWQ5TCoKr0txuMMKhRiDZzfei-FiZL5ioafKeAfPgHbgSifZQJM4htShI0q2YRSfNEYL_kypt1GwzavJGGaoklp4H4FltLROip_O9Amp0DPPUHSTNIuh64qnMyKLqxi0Cijm5qGKpBJ1EbW7nq2dEfsVQn2AxGarl_JVCyMDGBb8cfzkKL7SqMooCVUh8xfwxhY3ac0oWIbNpnDU7CnNUHE6NBB_D8NR_CTnTW2CxA21HUnaXIwrRL5unpzCdYw3yKYYZMb09ZXJeySzm_IanMQ";
/// AUD_LIST + azp "other".
const AZP_OTHER: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImV4cCI6MTkwMDAwMDAwMCwibm9uY2UiOiJuMG5jZS10ZXN0LXZhbHVlLTIyY2hyIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiYXVkIjpbIm90aGVyIiwiYXBwX3Rlc3QiXSwiYXpwIjoib3RoZXIifQ.Dr1jVoj_xrVXo6nwDFboj2n2KYiKaX-4EqNBu_CoaiupwejB4SzFXJHdbxeoqkrZPp55b4aOlIzKR_uJWwn8Zmr4nYFHjFZoOkNpdIZL6TtmzV7uoH12rdLwUuxLw2NuIw2ALzjPyjTG-_-mNbe7VfGwKq-qws6GEpt_MJZm2J-M63lu0iGHGcGIb1zy23El45JRdQVzGGnQmL2l6msIitZU4pot6DTr1hfRPLMB-Vue2nLYUW451g8fzEU7kVEzJDnp_KmROw0svdwSoGdTTrOSOguzTTh0G6IyxcmROy8NdDNU5TLqXTWXNiLhXQhrm-fIbJI_A2gEJilCuQXZ4g";
const EXP: i64 = 1_900_000_000;
const NONCE: &str = "n0nce-test-value-22chr";

fn rsa(kid: &str, e: &str) -> String {
    format!(r#"{{"kty":"RSA","use":"sig","alg":"RS256","kid":"{kid}","n":"{N}","e":"{e}"}}"#)
}

fn jwks(keys: &[String]) -> Jwks {
    Jwks::parse(format!(r#"{{"keys":[{}]}}"#, keys.join(",")).as_bytes()).unwrap()
}

fn expect(now: i64) -> Expect<'static> {
    Expect {
        issuer: "https://auth.openai.com",
        audience: "app_test",
        nonce: NONCE,
        now,
    }
}

fn check(token: &str, e: &Expect<'_>) -> Result<Claims, JwtFail> {
    verify_id_token(token, &jwks(&[rsa("k1", "AQAB")]), e)
}

fn fail(token: &str, e: &Expect<'_>) -> JwtFail {
    check(token, e).unwrap_err()
}

/// GOOD 의 헤더만 바꾼 토큰(서명은 그대로).
fn with_header(header: &str) -> String {
    let rest = GOOD.split_once('.').unwrap().1;
    format!("{}.{rest}", URL_SAFE_NO_PAD.encode(header))
}

#[test]
fn valid_token_returns_claims_without_leaking_them_in_debug() {
    let c = check(GOOD, &expect(EXP - 3600)).unwrap();
    assert_eq!(c.sub.as_deref(), Some("user-1"));
    assert_eq!(c.email.as_deref(), Some("a@example.com"));
    assert_eq!(format!("{c:?}"), "Claims(..)");
}

#[test]
fn audience_string_or_list_must_contain_client_id() {
    assert!(check(AUD_ONE, &expect(0)).is_ok());
    let other = Expect {
        audience: "app_other",
        ..expect(0)
    };
    assert_eq!(fail(GOOD, &other), JwtFail::BadAudience);
    assert_eq!(fail(AUD_ONE, &other), JwtFail::BadAudience);
    assert_eq!(fail(AZP_OK, &other), JwtFail::BadAudience);
}

#[test]
fn several_audiences_require_azp_to_be_the_client_id() {
    assert!(check(AZP_OK, &expect(0)).is_ok());
    assert_eq!(fail(AUD_LIST, &expect(0)), JwtFail::BadAudience);
    assert_eq!(fail(AZP_OTHER, &expect(0)), JwtFail::BadAudience);
}

#[test]
fn empty_expected_values_are_rejected_before_anything_else() {
    let cases = [
        Expect {
            issuer: "",
            ..expect(0)
        },
        Expect {
            audience: "",
            ..expect(0)
        },
        Expect {
            nonce: "",
            ..expect(0)
        },
    ];
    for e in &cases {
        assert_eq!(fail(GOOD, e), JwtFail::BadFormat);
    }
}

#[test]
fn issuer_must_match_exactly() {
    for issuer in ["https://auth.openai.com/", "https://evil.example"] {
        let e = Expect {
            issuer,
            ..expect(0)
        };
        assert_eq!(fail(GOOD, &e), JwtFail::BadIssuer);
    }
}

#[test]
fn expiry_allows_sixty_seconds_of_clock_skew() {
    assert!(check(GOOD, &expect(EXP + 59)).is_ok());
    assert_eq!(fail(GOOD, &expect(EXP + 60)), JwtFail::Expired);
    assert_eq!(fail(GOOD, &expect(i64::MAX)), JwtFail::Expired);
}

#[test]
fn nonce_must_match() {
    for nonce in ["n0nce-test-value-22chs", "n0nce-test-value-22ch"] {
        let e = Expect { nonce, ..expect(0) };
        assert_eq!(fail(GOOD, &e), JwtFail::BadNonce);
    }
}

#[test]
fn only_rs256_is_accepted() {
    for alg in ["none", "HS256", "RS384", "PS256", "rs256"] {
        let t = with_header(&format!(r#"{{"alg":"{alg}","kid":"k1"}}"#));
        assert_eq!(fail(&t, &expect(0)), JwtFail::BadAlg, "{alg}");
    }
    let unsigned = with_header(r#"{"alg":"none"}"#);
    let unsigned = format!("{}.", unsigned.rsplit_once('.').unwrap().0);
    assert_eq!(fail(&unsigned, &expect(0)), JwtFail::BadAlg);
}

#[test]
fn kid_is_required_and_must_be_known() {
    let missing = with_header(r#"{"alg":"RS256"}"#);
    let unknown = with_header(r#"{"alg":"RS256","kid":"k9"}"#);
    assert_eq!(fail(&missing, &expect(0)), JwtFail::UnknownKey);
    assert_eq!(fail(&unknown, &expect(0)), JwtFail::UnknownKey);
}

#[test]
fn critical_header_extensions_are_rejected() {
    let t = with_header(r#"{"alg":"RS256","kid":"k1","crit":["b64"]}"#);
    assert_eq!(fail(&t, &expect(0)), JwtFail::BadFormat);
}

#[test]
fn tampered_signature_or_payload_or_wrong_key_fails_signature() {
    let (signed, sig) = GOOD.rsplit_once('.').unwrap();
    let mut bytes = URL_SAFE_NO_PAD.decode(sig).unwrap();
    bytes[100] ^= 1;
    let flipped = format!("{signed}.{}", URL_SAFE_NO_PAD.encode(&bytes));
    assert_eq!(fail(&flipped, &expect(0)), JwtFail::BadSignature);

    let other_payload = AUD_LIST.split('.').nth(1).unwrap();
    let (h, _) = GOOD.split_once('.').unwrap();
    let swapped = format!("{h}.{other_payload}.{sig}");
    assert_eq!(fail(&swapped, &expect(0)), JwtFail::BadSignature);

    let wrong_key = jwks(&[rsa("k1", "Aw")]);
    assert_eq!(
        verify_id_token(GOOD, &wrong_key, &expect(0)).unwrap_err(),
        JwtFail::BadSignature
    );
}

#[test]
fn malformed_tokens_are_rejected() {
    let (h, rest) = GOOD.split_once('.').unwrap();
    for t in [
        String::new(),
        h.to_owned(),
        format!("{h}.x"),
        format!("{GOOD}.x"),
        format!("{h}=.{rest}"),
        format!("{h}!.{rest}"),
        format!("{GOOD}="),
    ] {
        assert_eq!(fail(&t, &expect(0)), JwtFail::BadFormat, "{t}");
    }
}

#[test]
fn oversized_token_is_rejected_before_decoding() {
    let t = "a".repeat(limits::get().id_token_max_bytes + 1);
    assert_eq!(fail(&t, &expect(0)), JwtFail::TooLarge);
}

#[test]
fn jwks_ignores_non_rsa_and_incomplete_keys() {
    let ec = r#"{"kty":"EC","crv":"P-256","kid":"k1","x":"AA","y":"AA"}"#.to_owned();
    let no_kid = format!(r#"{{"kty":"RSA","n":"{N}","e":"AQAB"}}"#);
    let bad_n = r#"{"kty":"RSA","kid":"k2","n":"!!","e":"AQAB"}"#.to_owned();
    let enc = rsa("k3", "AQAB").replace(r#""use":"sig""#, r#""use":"enc""#);
    let set = jwks(&[ec, no_kid, bad_n, enc, rsa("k1", "AQAB")]);
    assert_eq!(set.0.len(), 1);
    assert!(verify_id_token(GOOD, &set, &expect(0)).is_ok());
}

#[test]
fn broken_or_oversized_jwks_is_rejected() {
    let parse = |s: &str| Jwks::parse(s.as_bytes()).unwrap_err();
    assert_eq!(parse("{"), JwtFail::BadFormat);
    assert_eq!(parse(r#"{"keys":{}}"#), JwtFail::BadFormat);
    assert_eq!(parse("[]"), JwtFail::BadFormat);
    let dup = format!(
        r#"{{"keys":[{},{}]}}"#,
        rsa("k1", "AQAB"),
        rsa("k1", "AQAB")
    );
    assert_eq!(parse(&dup), JwtFail::BadFormat);
    let many = vec!["{}"; limits::get().jwks_max_keys + 1].join(",");
    assert_eq!(parse(&format!(r#"{{"keys":[{many}]}}"#)), JwtFail::TooLarge);
    let big = format!(
        r#"{{"keys":[],"pad":"{}"}}"#,
        "a".repeat(limits::get().jwks_max_bytes)
    );
    assert_eq!(parse(&big), JwtFail::TooLarge);
}
