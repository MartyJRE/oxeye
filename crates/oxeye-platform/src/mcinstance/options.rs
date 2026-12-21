use std::collections::HashMap;
use std::path::Path;

/// Parsed `options.txt` (`key:value` per line).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    values: HashMap<String, String>,
}

pub fn read_options(path: &Path) -> Option<Options> {
    std::fs::read_to_string(path).ok().map(|text| Options::parse(&text))
}

impl Options {
    pub fn parse(text: &str) -> Self {
        let values = text
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .collect();
        Self { values }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// `None` for `NaN` and infinities too, which Rust parses but no consumer can use.
    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key)?.parse().ok().filter(|v: &f64| v.is_finite())
    }

    /// Vertical FOV in degrees. Minecraft (1.8 through current releases) stores the slider position
    /// `(fov - 70) / 40` in `options.txt`: `fov:0.0` is 70, `fov:1.0` is 110 and `fov:-1.0` is 30. Its source
    /// reads it back as `value * 40 + 70` (`GameSettings`/`Options`). The minecraft.wiki lists degrees (30 to 110),
    /// so a value outside [-1.5, 1.5] is taken as degrees, which is unambiguous because the minimum FOV is 30.
    pub fn fov_degrees(&self) -> Option<f64> {
        let raw = self.get_f64("fov")?;
        Some(if raw.abs() <= 1.5 { 70.0 + 40.0 * raw } else { raw })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lines_and_fov_forms() {
        let o = Options::parse("version:3465\nfov:0.5\nlang:en_us\nresourcePacks:[\"vanilla\"]\nbroken line\n");
        assert_eq!(o.get("lang"), Some("en_us"));
        assert_eq!(o.get("resourcePacks"), Some("[\"vanilla\"]"));
        assert_eq!(o.fov_degrees(), Some(90.0));
        assert_eq!(Options::parse("fov:90.0").fov_degrees(), Some(90.0));
        assert_eq!(Options::parse("fov:-1.0").fov_degrees(), Some(30.0));
        assert_eq!(Options::parse("fov:1.0\r\n").fov_degrees(), Some(110.0));
        assert_eq!(Options::parse("fov:0.0").fov_degrees(), Some(70.0));
        assert_eq!(Options::parse("fov:-0.5").fov_degrees(), Some(50.0));
        assert_eq!(Options::parse("fov:70").fov_degrees(), Some(70.0));
        assert_eq!(Options::parse("fov:30.0").fov_degrees(), Some(30.0));
        assert_eq!(Options::parse("fov:110").fov_degrees(), Some(110.0));
        assert_eq!(Options::parse("fov:abc").fov_degrees(), None);
        assert_eq!(Options::parse("").fov_degrees(), None);
    }

    #[test]
    fn non_finite_numbers_are_not_values() {
        for text in ["fov:NaN", "fov:nan", "fov:inf", "fov:-infinity", "fov:1e999"] {
            assert_eq!(Options::parse(text).fov_degrees(), None, "{text}");
        }
    }
}
