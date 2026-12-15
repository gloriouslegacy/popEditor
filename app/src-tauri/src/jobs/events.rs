// jobs events: 진행 이벤트 JobEvent(Tauri Channel, 작업마다 1개 — baseline D1, s4-structure §3).
// 화면 타입은 ipc 가 손으로 맞춘다(ts-rs 는 core 만 씀). 경과 초는 화면이 `started` 부터 센다.
use popeditor_core::{Design, DesignChange, Preset};
use serde::Serialize;

use super::edit::Edited;
use super::generate::{Failure, Generated, Progress, Variant};
use super::select::Providers;
use super::Cause;
use crate::ai::conn::short_name;
use crate::ai::usage::UsageCache;
use crate::error::AppError;

/// 연결 id·짧은 이름.
#[derive(Serialize)]
pub(crate) struct ProviderRef {
    id: &'static str,
    name: &'static str,
}

impl ProviderRef {
    fn of(id: &'static str) -> Self {
        Self {
            id,
            name: short_name(id),
        }
    }
}

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum JobEvent {
    /// 1단계는 세 제공자 모두 단계 구분 없음(`stepped:false`, spec F6 사용자 확정).
    Started {
        job_id: String,
        provider: ProviderRef,
        stepped: bool,
    },
    /// 형식 오류 1회 자동 재요청.
    Retrying {
        reason: &'static str,
    },
    /// `provider` 는 카드의 제공자 이름(spec F5 출력).
    Done {
        requested: usize,
        provider: ProviderRef,
        preset: Box<Preset>,
        designs: Vec<Variant>,
    },
    /// AI 대화 수정 결과(spec F7). `skipped` > 0 이면 화면이 `일부 변경을 적용하지 못했습니다`.
    Edited {
        provider: ProviderRef,
        design: Design,
        changes: Vec<DesignChange>,
        skipped: usize,
    },
    Failed {
        error: AppError,
        retry_other: Option<ProviderRef>,
    },
    Cancelled,
}

impl JobEvent {
    pub(crate) fn progress(job_id: &str, p: Progress) -> Self {
        match p {
            Progress::Started(id) => Self::Started {
                job_id: job_id.to_owned(),
                provider: ProviderRef::of(id),
                stepped: false,
            },
            Progress::Retrying => Self::Retrying {
                reason: "badResponse",
            },
        }
    }

    /// 생성 결과 → 마지막 이벤트. 취소는 실패 화면 없이 `cancelled`. 실행 전 거부(제공자 없음·사용 불가 등)는
    /// 재시도 버튼 없이 실패(spec F6).
    pub(crate) fn finished(
        result: Result<Generated, Failure>,
        requested: usize,
        preset: Preset,
        providers: &Providers,
    ) -> Self {
        match result {
            Ok(g) => Self::Done {
                requested,
                provider: ProviderRef::of(g.provider),
                preset: Box::new(preset),
                designs: g.designs,
            },
            Err(f) => Self::failure(f, providers),
        }
    }

    /// 수정 결과 → 마지막 이벤트. 실패·취소·재시도 버튼은 생성과 같은 규칙(spec F7 "F6 표와 같은 코드·버튼").
    pub(crate) fn edited(result: Result<Edited, Failure>, providers: &Providers) -> Self {
        match result {
            Ok(e) => Self::Edited {
                provider: ProviderRef::of(e.provider),
                design: e.design,
                changes: e.changes,
                skipped: e.skipped,
            },
            Err(f) => Self::failure(f, providers),
        }
    }

    fn failure(f: Failure, providers: &Providers) -> Self {
        let (error, retry_other) = match f {
            Failure::Failed(_, Cause::Cancelled, _) => return Self::Cancelled,
            // 깨진 첨부는 연결을 바꿔도 같아 다른 제공자 재시도를 숨긴다(spec F12, 2026-12-10 사용자 확정).
            Failure::Refused(error) | Failure::Failed(_, Cause::FileBroken, error) => (error, None),
            Failure::Failed(id, _, error) => {
                (error, providers.retry_other(id).map(ProviderRef::of))
            }
        };
        Self::Failed { error, retry_other }
    }

    /// 시안을 빠짐없이 얻었으면 그 연결이 토큰 거절로 쉬던 사용량 자동 조회를 푼다(spec F13). 화면이 이 이벤트를
    /// 받고 하는 조회보다 먼저 풀리게 보내기 전에 부른다. 일부만 얻었거나 실패·취소면 그대로 둔다.
    pub(crate) fn resume_usage(&self, usage: &UsageCache) {
        let id = match self {
            Self::Done {
                requested,
                provider,
                designs,
                ..
            } if designs.len() == *requested => provider.id,
            Self::Edited {
                provider,
                skipped: 0,
                ..
            } => provider.id,
            _ => return,
        };
        usage.resume(id);
    }

    /// 로그 칸용 이름(serde tag 와 같음).
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Started { .. } => "started",
            Self::Retrying { .. } => "retrying",
            Self::Done { .. } => "done",
            Self::Edited { .. } => "edited",
            Self::Failed { .. } => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
