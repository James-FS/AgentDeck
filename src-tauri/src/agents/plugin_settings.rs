use crate::resources::inventory::PluginSetting;
use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

pub(crate) enum UserPluginSettings {
    Read(BTreeMap<String, PluginSetting>),
    Unavailable,
}

impl UserPluginSettings {
    pub(super) fn read(
        path: &Path,
        parse: impl FnOnce(&str) -> Option<BTreeMap<String, PluginSetting>>,
    ) -> Self {
        match path.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Self::Read(BTreeMap::new()),
            Ok(meta) if meta.is_file() => {}
            _ => return Self::Unavailable,
        }
        // Do not follow redirected configuration files or read outside the selected instance.
        if crate::backup::check(path).is_err() {
            return Self::Unavailable;
        }
        match fs::read_to_string(path)
            .ok()
            .and_then(|text| parse(text.trim_start_matches('\u{feff}')))
        {
            Some(settings) => Self::Read(settings),
            None => Self::Unavailable,
        }
    }

    pub(super) fn setting(&self, id: &str) -> PluginSetting {
        match self {
            Self::Read(settings) => settings
                .get(id)
                .copied()
                .unwrap_or(PluginSetting::Unspecified),
            Self::Unavailable => PluginSetting::Unavailable,
        }
    }
}

// These ids refer to a logical plugin independently of its cached package versions.
pub(super) fn marketplace_id(id: &str) -> Option<(&str, &str)> {
    let (name, market) = id.split_once('@')?;
    let segment = |value: &str| {
        value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (segment(name) && segment(market)).then_some((name, market))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn redirected_settings_are_unavailable_without_parsing() {
        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        fs::write(&outside, "outside").unwrap();
        let path = temp.path().join("settings.json");
        std::os::unix::fs::symlink(&outside, &path).unwrap();
        let state = UserPluginSettings::read(&path, |_| {
            panic!("must not parse a redirected settings file")
        });
        assert_eq!(state.setting("fixture@market"), PluginSetting::Unavailable);
    }
}
