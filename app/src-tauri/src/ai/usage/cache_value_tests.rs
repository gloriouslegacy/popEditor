// 보관 값 테스트(cache_tests.rs 의 하위 모듈): T13.7 옛 값 시간·초기화 지난 창, T13.5 키 없음·키 잠김, 계정 종류, T13.4 agy 미룸.
use super::*;

fn with_plan(used_percent: f64) -> Fetched {
    Ok(Reading {
        plan: Some("plus".into()),
        ..ok(used_percent)?
    })
}

fn nothing(failure: Failure) -> Usage {
    Usage {
        windows: Vec::new(),
        plan: None,
        fetched_at: None,
        failure: Some(failure),
        hidden: false,
    }
}

/// T13.7 옛 값 30분·24시간. 계정 종류도 값과 함께 남고 함께 사라진다.
#[test]
fn old_value_is_kept_thirty_minutes_or_a_day_by_failure_kind() {
    let cases = [
        (Failure::Timeout, 30 * MIN),
        (Failure::RateLimited(None), 24 * HOUR),
        (Failure::Unauthorized, 24 * HOUR),
    ];
    for (failure, keep) in cases {
        let s = Scripted::new();
        let first = s.fetches(true, with_plan(92.0));
        assert_eq!(first.plan.as_deref(), Some("plus"));
        s.clock.advance(keep);
        let old = Usage {
            failure: Some(failure),
            ..first
        };
        assert_eq!(s.fetches(true, Err(failure)), old);

        s.clock.advance(1);
        assert_eq!(s.rests(true), nothing(failure));
    }
}

/// T13.7 초기화 지난 창.
#[test]
fn window_past_its_reset_is_hidden_even_without_a_failure() {
    let s = Scripted::new();
    let windows = vec![
        window(WindowKind::FiveHour, 80.0, Some(60)),
        window(WindowKind::Weekly, 40.0, Some(HOUR)),
        window(WindowKind::ModelWeekly("Nova".into()), 7.0, None),
    ];
    let first = s.fetches(false, Ok(windows.into()));
    assert_eq!(percents(&first), [80.0, 40.0, 7.0]);
    s.clock.advance(59);
    assert_eq!(percents(&s.rests(false)), [80.0, 40.0, 7.0]);
    s.clock.advance(1);
    assert_eq!(percents(&s.rests(false)), [40.0, 7.0]);
    let failed = s.fetches(true, Err(Failure::RateLimited(None)));
    assert_eq!(percents(&failed), [40.0, 7.0]);
    s.clock.advance(HOUR);
    let later = s.fetches(true, Err(Failure::RateLimited(None)));
    assert_eq!(percents(&later), [7.0]);
}

#[test]
fn invalidate_and_discard_drop_the_value_the_plan_and_the_rest() {
    for drop_value in [UsageCache::invalidate, UsageCache::discard] {
        let s = Scripted::new();
        s.fetches(false, with_plan(99.0));
        drop_value(&s.cache, "claude");
        let failed = s.fetches(true, Err(Failure::Timeout));
        assert_eq!(failed, nothing(Failure::Timeout));
    }
}

/// T13.5: 키가 없어졌거나 잠겼으면 앞 값도 남기지 않는다.
#[test]
fn t13_5_missing_or_locked_key_drops_the_old_value() {
    for failure in [Failure::KeyMissing, Failure::KeyLocked] {
        let s = Scripted::new();
        s.fetches(true, ok(40.0));
        s.clock.advance(3);
        assert_eq!(s.fetches(true, Err(failure)), nothing(failure));
    }
}

/// F13 Antigravity: 모델을 실행한 흔적이 있던 조회는 옛 값도 보이지 않는다(`--`).
#[test]
fn model_ran_drops_the_old_value() {
    let s = Scripted::new();
    s.fetches(true, with_plan(40.0));
    s.clock.advance(3);
    let failure = Failure::ModelRan;
    assert_eq!(s.fetches(true, Err(failure)), nothing(failure));
}

/// 보관 값만 물어 실제 CLI·키링·네트워크를 쓰지 않는다.
#[test]
fn t13_5_app_cache_has_claude_agy_and_openrouter() {
    let cache = UsageCache::new();
    let known = ["claude", "agy", "openrouter"].map(|id| cache.kept(id).is_some());
    assert_eq!(known, [true, true, true]);
}

/// T13.4: CLI 가 허용되지 않으면 agy 는 CLI 를 띄우지 않고 미룬다(조회 함수에 닿지 않으니 프로세스 0개).
#[test]
fn t13_4_agy_is_deferred_while_cli_is_not_allowed() {
    let (_, fetch) = sources::all()
        .into_iter()
        .find(|(id, _)| *id == "agy")
        .expect("agy source");
    let ask = Ask {
        cancel: Arc::default(),
        cli: false,
    };
    assert!(matches!(fetch(&ask), Outcome::Deferred(None)));
}
