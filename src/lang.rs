use std::sync::LazyLock;

use objc2_foundation::NSLocale;

/// The same words in English, Korean and Japanese.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words(pub &'static str, pub &'static str, pub &'static str);

static CODE: LazyLock<&'static str> = LazyLock::new(|| {
    let wanted = NSLocale::preferredLanguages();
    choose(wanted.iter().map(|tag| tag.to_string()))
});

/// The first language of the Mac that the app speaks.
pub fn code() -> &'static str {
    *CODE
}

fn choose(wanted: impl Iterator<Item = String>) -> &'static str {
    let known = |tag: String| {
        ["en", "ko", "ja"]
            .into_iter()
            .find(|code| tag.split('-').next() == Some(code))
    };
    wanted.filter_map(known).next().unwrap_or("en")
}

impl Words {
    pub fn get(self) -> &'static str {
        match code() {
            "ko" => self.1,
            "ja" => self.2,
            _ => self.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_language_it_knows() {
        let choose = |tags: &[&str]| choose(tags.iter().map(|tag| tag.to_string()));
        assert_eq!(choose(&["fr-FR", "ja-JP", "ko-KR"]), "ja");
        assert_eq!(choose(&["ko-Kore-KR"]), "ko");
        assert_eq!(choose(&["de-DE"]), "en");
        assert_eq!(choose(&[]), "en");
    }
}
