// jobs pick: 자동 템플릿 배정(spec F5 출력, s4-structure §5, 순수). 난수는 seed 인자로 받는다(테스트에서 고정).
use std::cmp::Ordering;

/// 배정 후보: 템플릿 id 와 기준 캔버스 크기.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidate<'a> {
    pub id: &'a str,
    pub width: u32,
    pub height: u32,
    /// 사진 자리(role logo 가 아닌 이미지 자리)가 있다.
    pub photo: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Assignment<'a> {
    /// 시안 순서대로 템플릿 id(길이 n).
    pub ids: Vec<&'a str>,
    /// 방향 맞는 후보가 n 보다 적어 같은 템플릿을 다시 썼다.
    pub reused: bool,
}

/// `chosen`(직접 선택)이 있으면 n개 모두 그 템플릿. 없으면 프리셋 방향의 후보(정사각 프리셋은 전부)를
/// seed 로 섞어 앞에서부터 서로 다르게, 모자라면 돌려 쓴다. `photos`(사진 첨부 있음)면 그중 사진 자리 있는 후보만,
/// 하나도 없으면 방향 후보 전부(spec F5). 방향 맞는 후보가 없으면 None
/// (기본 템플릿이 방향마다 있어 정상 흐름에서는 생기지 않는다).
pub(crate) fn assign<'a>(
    preset: (u32, u32),
    candidates: &[Candidate<'a>],
    n: usize,
    chosen: Option<&'a str>,
    seed: u64,
    photos: bool,
) -> Option<Assignment<'a>> {
    if let Some(id) = chosen {
        return Some(Assignment {
            ids: vec![id; n],
            reused: false,
        });
    }
    let want = orientation(preset.0, preset.1);
    let fits = |c: &&Candidate| want == Ordering::Equal || orientation(c.width, c.height) == want;
    let ids = |photo_only: bool| -> Vec<&'a str> {
        let usable = candidates.iter().filter(fits);
        usable
            .filter(|c| c.photo || !photo_only)
            .map(|c| c.id)
            .collect()
    };
    let mut pool = ids(photos);
    if pool.is_empty() {
        pool = ids(false);
    }
    if pool.is_empty() {
        return None;
    }
    shuffle(&mut pool, seed);
    Some(Assignment {
        ids: pool.iter().cycle().take(n).copied().collect(),
        reused: pool.len() < n,
    })
}

/// 높이 대 너비: Greater = 세로, Less = 가로, Equal = 정사각.
fn orientation(width: u32, height: u32) -> Ordering {
    height.cmp(&width)
}

/// Fisher–Yates, 난수원은 splitmix64.
fn shuffle(v: &mut [&str], mut seed: u64) {
    for i in (1..v.len()).rev() {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        v.swap(i, (z % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const PORTRAIT: (u32, u32) = (1080, 1920);
    const LANDSCAPE: (u32, u32) = (1920, 1080);
    const IDS: [&str; 10] = [
        "builtin-sale-portrait",
        "builtin-sale-landscape",
        "builtin-new-portrait",
        "builtin-new-landscape",
        "builtin-event-portrait",
        "builtin-event-landscape",
        "builtin-floor-portrait",
        "builtin-floor-landscape",
        "builtin-brand-portrait",
        "builtin-brand-landscape",
    ];

    /// 기본 10종 모양: `-portrait` 는 1080×1920, `-landscape` 는 1920×1080, 사진 자리는 세일·신상품만.
    fn builtins() -> Vec<Candidate<'static>> {
        IDS.iter()
            .map(|&id| {
                let portrait = id.ends_with("portrait");
                let (width, height) = if portrait { PORTRAIT } else { LANDSCAPE };
                let photo = id.contains("-sale-") || id.contains("-new-");
                Candidate {
                    id,
                    width,
                    height,
                    photo,
                }
            })
            .collect()
    }

    fn distinct(ids: &[&str]) -> usize {
        ids.iter().collect::<BTreeSet<_>>().len()
    }

    #[test]
    fn t5_1_auto_picks_distinct_templates_of_preset_orientation() {
        let all = builtins();
        for (preset, suffix) in [((1080, 1350), "portrait"), ((1920, 600), "landscape")] {
            for n in 1..=4 {
                for seed in 0..50 {
                    let got = assign(preset, &all, n, None, seed, false).expect("candidates");
                    assert_eq!((got.ids.len(), distinct(&got.ids)), (n, n), "{n} {seed}");
                    assert!(got.ids.iter().all(|id| id.ends_with(suffix)), "{got:?}");
                    assert!(!got.reused);
                }
            }
        }
    }

    #[test]
    fn square_preset_uses_every_orientation() {
        let all = builtins();
        let mut seen = BTreeSet::new();
        for seed in 0..50 {
            let got = assign((1000, 1000), &all, 4, None, seed, false).expect("candidates");
            assert_eq!(distinct(&got.ids), 4);
            seen.extend(got.ids);
        }
        assert!(seen.iter().any(|id| id.ends_with("portrait")));
        assert!(seen.iter().any(|id| id.ends_with("landscape")));
    }

    #[test]
    fn square_template_is_not_a_candidate_for_portrait_preset() {
        let square = Candidate {
            id: "mine-square",
            width: 800,
            height: 800,
            photo: false,
        };
        let tall = Candidate {
            id: "mine-tall",
            height: 900,
            ..square
        };
        let got = assign(PORTRAIT, &[square, tall], 1, None, 7, false).expect("candidates");
        assert_eq!(got.ids, ["mine-tall"]);
        assert_eq!(assign(PORTRAIT, &[square], 1, None, 7, false), None);
    }

    #[test]
    fn fewer_candidates_than_n_reuse_and_flag() {
        let all = builtins();
        let two = [all[0], all[2]];
        let got = assign(PORTRAIT, &two, 4, None, 3, false).expect("candidates");
        let shape = (got.ids.len(), distinct(&got.ids), got.reused);
        assert_eq!(shape, (4, 2, true));
        // 돌려 쓸 때도 이웃한 두 시안은 서로 다르다.
        assert!(got.ids.windows(2).all(|w| w[0] != w[1]), "{got:?}");
    }

    #[test]
    fn t5_13_photos_pick_only_photo_templates_and_vary_by_layout_when_short() {
        let all = builtins();
        for n in 1..=4 {
            for seed in 0..50 {
                let got = assign(PORTRAIT, &all, n, None, seed, true).expect("candidates");
                let photo = |id: &&str| id.contains("-sale-") || id.contains("-new-");
                assert!(got
                    .ids
                    .iter()
                    .all(|id| photo(id) && id.ends_with("portrait")));
                // 사진 템플릿이 2개뿐이라 3안부터 돌려 쓰고(배치 변형 규칙), 이웃한 두 시안은 다르다.
                assert_eq!((distinct(&got.ids), got.reused), (n.min(2), n > 2));
                assert!(got.ids.windows(2).all(|w| w[0] != w[1]), "{got:?}");
            }
        }
    }

    #[test]
    fn t5_13_no_photo_template_of_the_orientation_falls_back_to_all() {
        // 세로만 사진 자리가 있으면 가로 프리셋은 가로 전부에서 고른다.
        let all: Vec<_> = builtins()
            .into_iter()
            .map(|c| Candidate {
                photo: c.photo && c.id.ends_with("portrait"),
                ..c
            })
            .collect();
        for seed in 0..20 {
            let got = assign(LANDSCAPE, &all, 4, None, seed, true);
            assert_eq!(got, assign(LANDSCAPE, &all, 4, None, seed, false));
            let got = got.expect("candidates");
            assert_eq!((distinct(&got.ids), got.reused), (4, false));
            assert!(got.ids.iter().all(|id| id.ends_with("landscape")));
        }
    }

    #[test]
    fn t5_8_direct_choice_uses_same_template_for_all() {
        // 사진 첨부가 있어도 직접 고른 템플릿 그대로다.
        let got = assign(LANDSCAPE, &builtins(), 3, Some("mine-1"), 9, true).expect("direct");
        assert_eq!(got.ids, ["mine-1"; 3]);
        assert!(!got.reused);
    }

    #[test]
    fn seed_is_deterministic_and_varies_result() {
        let all = builtins();
        let a = assign(PORTRAIT, &all, 3, None, 42, false);
        assert_eq!(a, assign(PORTRAIT, &all, 3, None, 42, false));
        let firsts: BTreeSet<_> = (0..50)
            .map(|s| {
                assign(PORTRAIT, &all, 1, None, s, false)
                    .expect("candidates")
                    .ids[0]
            })
            .collect();
        assert_eq!(firsts.len(), 5, "{firsts:?}");
    }
}
