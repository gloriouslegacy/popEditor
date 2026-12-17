// settings 연결 명령(spec F12, design/connect.md 공개 명령 표): `settings_set_enabled`·우선순위·키 명령 id 검사와
// 연결 7종 화면 값(`ai::board` 상태 9종·자동 대상·배지). commands.rs 의 하위 모듈(`#[path]`), 같은 Ctx·종단 `finish`.
use std::collections::BTreeMap;

use log::Level;
use tauri::AppHandle;

use super::dto::{
    self, badge_str, lamp_str, state_str, BoardDto, ConnBadgeDto, ConnRowDto, SubDotDto,
};
use super::{blocking, current, short, shown_key, Ctx, Overview};
use crate::ai::conn::{Conn, Group, CONNS};
use crate::ai::keys::KeyState;
use crate::ai::{board, Board, Inputs, StatusRow, SubState};
use crate::error::AppError;
use crate::settings::{format_error, Prefs};

const ORDER_EXAMPLE: &str = r#"["claude","codex","agy"]"#;

/// provider = 구독 id, enabled false = '이 앱에서 쓰지 않음'. 구독이 아닌 id 는 E_FORMAT, 쓰기 실패 E_SAVE.
#[tauri::command]
pub(crate) async fn settings_set_enabled(
    app: AppHandle,
    provider: String,
    enabled: bool,
) -> Overview {
    let ctx = format!("provider={:?} enabled={enabled}", short(&provider));
    blocking(app, "set_enabled", Level::Info, ctx, move |c| {
        set_enabled(c, &provider, enabled)
    })
    .await
}

pub(super) fn set_enabled(c: &Ctx, provider: &str, enabled: bool) -> Overview {
    if !subs().any(|s| s == provider) {
        return Err(format_error("provider", "claude"));
    }
    c.store.update(|p| {
        p.disabled.retain(|d| d != provider);
        if !enabled {
            p.disabled.push(provider.to_owned());
        }
    })?;
    if !enabled {
        c.usage.discard(provider);
    }
    current(c)
}

/// 기본 AI(F22): provider = 연결 7종 id 또는 null(지움). 7종 밖 E_FORMAT, 쓰기 실패 E_SAVE(메모리 이전 값).
/// 지금 쓸 수 없는 연결도 저장한다.
#[tauri::command]
pub(crate) async fn settings_set_default(app: AppHandle, provider: Option<String>) -> Overview {
    let ctx = format!("provider={:?}", provider.as_deref().map(short));
    blocking(app, "set_default", Level::Info, ctx, move |c| {
        set_default(c, provider.as_deref())
    })
    .await
}

pub(super) fn set_default(c: &Ctx, provider: Option<&str>) -> Overview {
    c.store.set_default(provider)?;
    current(c)
}

pub(super) fn subs() -> impl Iterator<Item = &'static str> {
    (CONNS.iter().filter(|c| c.group == Group::Sub)).map(|c| c.id)
}

/// 구독 3개가 정확히 한 번씩. 개수·모르는 id·키 연결 id·중복·빠진 id 는 모두 E_FORMAT(field=`order`).
pub(super) fn check_order(order: &[String]) -> Result<(), AppError> {
    let subs: Vec<_> = subs().collect();
    if order.len() == subs.len() && subs.iter().all(|s| order.iter().any(|o| o == s)) {
        return Ok(());
    }
    Err(format_error("order", ORDER_EXAMPLE))
}

/// 키 명령 id: API 키 연결만. 아니면 E_FORMAT(field=`id`).
pub(super) fn check_key_id(id: &str) -> Result<(), AppError> {
    if CONNS.iter().any(|c| c.id == id && c.group == Group::Key) {
        return Ok(());
    }
    Err(format_error("id", "anthropic"))
}

/// 연결 id → 키 상태·끝 4자리. 키링 항목을 가진 연결 4개만, 화면 값 한 번에 한 번씩 읽는다.
pub(super) type Shown = BTreeMap<&'static str, (KeyState, Option<String>)>;

/// 끝 4자리는 API 키 연결만(OpenRouter 토큰은 상태만).
pub(super) fn shown_keys(c: &Ctx) -> Shown {
    (CONNS.iter())
        .filter(|k| k.key_target.is_some())
        .map(|k| (k.id, shown_key(c, k.id, k.group == Group::Key)))
        .collect()
}

/// 연결 7종 화면 값. `logging_in` 은 로그인 중인 연결. '구독이 아닌 방식' 판별은 아직 없어 비워 넘긴다(P23).
pub(super) fn board_dto(
    prefs: &Prefs,
    rows: Option<&[StatusRow]>,
    shown: &Shown,
    logging_in: Option<&str>,
) -> BoardDto {
    let keys = (shown.iter())
        .map(|(id, (state, _))| (id.to_string(), *state))
        .collect();
    let b = board(&Inputs {
        rows,
        keys: &keys,
        non_sub: &[],
        logging_in,
        disabled: &prefs.disabled,
        order: &prefs.order,
    });
    let (lead, lamps) = b.badge();
    let dots = (b.subs.iter().zip(lamps))
        .map(|(&(id, _), l)| SubDotDto {
            id,
            lamp: lamp_str(l),
        })
        .collect();
    let conns = (CONNS.iter())
        .map(|k| conn_row(k, &b, shown.get(k.id), prefs))
        .collect();
    BoardDto {
        conns,
        disabled: prefs.disabled.clone(),
        auto: b.auto,
        conn_badge: ConnBadgeDto {
            state: badge_str(lead),
            dots,
        },
        key_locked: b.locked,
    }
}

fn conn_row(
    k: &Conn,
    b: &Board,
    shown: Option<&(KeyState, Option<String>)>,
    prefs: &Prefs,
) -> ConnRowDto {
    let sub = (b.subs.iter()).find(|e| e.0 == k.id).map(|e| e.1);
    let key = (b.keys.iter()).find(|e| e.0 == k.id).map(|e| e.1);
    ConnRowDto {
        id: k.id,
        group: k.group,
        transport: k.transport,
        state: sub.map(state_str),
        lamp: sub.map(|s| lamp_str(s.lamp())),
        auto: sub.is_some_and(SubState::auto),
        direct: sub.map_or(key == Some(KeyState::Readable), SubState::direct),
        key_last4: shown.and_then(|s| s.1.clone()),
        key_locked: shown.is_some_and(|s| s.0 == KeyState::Locked),
        image_input: k.image_input,
        choice: dto::choice_dto(k.id, prefs),
    }
}
