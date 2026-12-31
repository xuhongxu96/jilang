//! Custom properties and the units that depend on the video.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{css, spec::StyleMap};

/// CSS custom properties, inherited down the tree.
#[derive(Debug, Clone, Default)]
pub struct Variables {
    values: BTreeMap<String, String>,
    /// Size of the video, for `vw` and `vh`.
    stage: (f32, f32),
}

impl Variables {
    pub fn new(stage: (f32, f32)) -> Self {
        Self { values: BTreeMap::new(), stage }
    }

    pub fn extended(&self, map: &StyleMap) -> Self {
        let mut all = self.clone();
        let own = map.iter().filter(|(k, _)| k.starts_with("--"));
        all.values.extend(own.map(|(k, v)| (k.clone(), css::text(v))));
        all
    }

    pub(super) fn substitute(&self, map: &StyleMap) -> StyleMap {
        map.iter()
            .map(|(key, value)| match value {
                Value::String(s) => (key.clone(), Value::String(css::viewport(&self.expand(s), self.stage))),
                _ => (key.clone(), value.clone()),
            })
            .collect()
    }

    fn expand(&self, s: &str) -> String {
        let Some(start) = s.find("var(") else {
            return s.to_owned();
        };
        let body = &s[start + 4..];
        let mut depth = 1;
        let end = body
            .char_indices()
            .find(|(_, c)| {
                depth += match c {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                depth == 0
            })
            .map_or(body.len(), |(i, _)| i);
        let (name, fallback) = body[..end].split_once(',').unwrap_or((&body[..end], ""));
        let value = self.values.get(name.trim()).map_or(fallback.trim(), String::as_str);
        self.expand(&format!("{}{value}{}", &s[..start], body.get(end + 1..).unwrap_or("")))
    }
}
