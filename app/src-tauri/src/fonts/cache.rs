// fonts::cache: 업로드 폰트 바이트 메모리 캐시(render.md R5). 키 = 자산 키, 업로드·삭제 명령이 무효화한다.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, PoisonError};

/// 폰트 바이트. 내장은 실행 파일에 박힌 정적 바이트, 업로드는 캐시가 공유하는 사본.
#[derive(Debug, Clone)]
pub(crate) enum FontBytes {
    Builtin(&'static [u8]),
    Upload(Arc<[u8]>),
}

impl Deref for FontBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Builtin(data) => data,
            Self::Upload(data) => data,
        }
    }
}

#[derive(Default)]
pub(super) struct FontCache(Mutex<HashMap<String, Arc<[u8]>>>);

impl FontCache {
    /// 캐시에 있으면 그것, 없으면 `load` 로 읽어 넣는다. `load` 가 None 이면 넣지 않는다.
    pub(super) fn get_or_load(
        &self,
        key: &str,
        load: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<Arc<[u8]>> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(data) = map.get(key) {
            return Some(Arc::clone(data));
        }
        let data: Arc<[u8]> = load()?.into();
        map.insert(key.to_owned(), Arc::clone(&data));
        Some(data)
    }

    pub(super) fn invalidate(&self, key: &str) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_once_until_invalidated() {
        let cache = FontCache::default();
        let mut loads = 0;
        let mut get = |cache: &FontCache| {
            cache.get_or_load("k", || {
                loads += 1;
                Some(vec![1, 2])
            })
        };
        assert_eq!(get(&cache).as_deref(), Some(&[1u8, 2][..]));
        get(&cache);
        cache.invalidate("k");
        get(&cache);
        assert_eq!(loads, 2);
        assert!(cache.get_or_load("missing", || None).is_none());
    }
}
