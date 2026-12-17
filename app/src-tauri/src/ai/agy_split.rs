// agy CLI 모델 id `<바탕>-<강도>` 를 바탕·강도로 나누는 순수 규칙(spec F18 'Antigravity 나누기'·실행 인자).
use super::model::Effort;

const SUFFIXES: [(&str, Effort); 4] = [
    ("low", Effort::Low),
    ("medium", Effort::Medium),
    ("high", Effort::High),
    ("xhigh", Effort::Xhigh),
];

/// 바탕 하나: 표시 이름과 낮음→높음 순 강도별 원래 CLI id. 강도가 없으면 `base` 가 원래 id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Base<'a> {
    pub(crate) base: &'a str,
    pub(crate) label: &'a str,
    pub(crate) efforts: Vec<(Effort, &'a str)>,
}

impl<'a> Base<'a> {
    /// 고른 강도를 이 바탕에 맞춘다: 있으면 그대로, 없으면 더 낮은 것 중 가장 높은 값 → 가장 낮은 값.
    pub(crate) fn fit(&self, chosen: Effort) -> Option<Effort> {
        let levels = self.efforts.iter().map(|&(e, _)| e);
        levels
            .clone()
            .filter(|&e| e <= chosen)
            .max()
            .or_else(|| levels.min())
    }

    /// 실행 인자로 갈 원래 CLI id. 강도 없는 바탕은 `None` 일 때만, 강도 있는 바탕은 있는 강도일 때만.
    pub(crate) fn cli_id(&self, effort: Option<Effort>) -> Option<&'a str> {
        match effort {
            None => self.efforts.is_empty().then_some(self.base),
            Some(e) => self
                .efforts
                .iter()
                .find(|&&(l, _)| l == e)
                .map(|&(_, id)| id),
        }
    }
}

/// CLI 출력 순서의 (id, 표시 이름) 목록을 바탕별로 묶는다(바탕 순서 = 처음 나온 순).
pub(crate) fn split<'a>(rows: &[(&'a str, &'a str)]) -> Vec<Base<'a>> {
    let mut out: Vec<Base<'a>> = Vec::new();
    for &(id, name) in rows {
        let (base, effort) = parse(id);
        let i = match out.iter().position(|b| b.base == base) {
            Some(i) => i,
            None => {
                out.push(Base {
                    base,
                    label: strip_label(name),
                    efforts: Vec::new(),
                });
                out.len() - 1
            }
        };
        if let Some(e) = effort {
            let entry = &mut out[i];
            // 끝 낱말 없는 id 는 같은 바탕의 끝 낱말 있는 id 가 오면 빠지므로 이름도 첫 끝 낱말 있는 id 것.
            if entry.efforts.is_empty() {
                entry.label = strip_label(name);
            }
            if let Err(at) = entry.efforts.binary_search_by_key(&e, |&(l, _)| l) {
                entry.efforts.insert(at, (e, id));
            }
        }
    }
    out
}

fn parse(id: &str) -> (&str, Option<Effort>) {
    let Some((base, last)) = id.rsplit_once('-').filter(|(b, _)| !b.is_empty()) else {
        return (id, None);
    };
    SUFFIXES
        .iter()
        .find(|(word, _)| last.eq_ignore_ascii_case(word))
        .map_or((id, None), |&(_, e)| (base, Some(e)))
}

fn strip_label(name: &str) -> &str {
    SUFFIXES
        .iter()
        .find_map(|(word, _)| {
            let cut = name.len().checked_sub(word.len() + 3)?;
            let end = name.get(cut..)?;
            end.eq_ignore_ascii_case(&format!(" ({word})"))
                .then(|| &name[..cut])
        })
        .unwrap_or(name)
}

#[cfg(test)]
#[path = "agy_split_tests.rs"]
mod tests;
