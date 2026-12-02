use chrono::{NaiveDateTime, Timelike};
use serde::Serializer;

/// RFC 3339 in UTC with trailing zeros trimmed from the fraction, the way Podium prints
/// timestamps: `2026-12-02T09:21:06.07497Z`. Columns are `timestamp without time zone` in UTC.
pub fn rfc3339(at: &NaiveDateTime) -> String {
    let mut out = at.format("%Y-%m-%dT%H:%M:%S").to_string();
    let micros = at.nanosecond() / 1_000;
    if micros > 0 {
        let fraction = format!("{micros:06}");
        out.push('.');
        out.push_str(fraction.trim_end_matches('0'));
    }
    out.push('Z');
    out
}

pub fn serialize_opt<S: Serializer>(at: &Option<NaiveDateTime>, serializer: S) -> Result<S::Ok, S::Error> {
    match at {
        Some(at) => serializer.serialize_str(&rfc3339(at)),
        None => serializer.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_the_fraction() {
        let at = NaiveDateTime::parse_from_str("2026-12-02 09:21:06.074970", "%Y-%m-%d %H:%M:%S%.f").unwrap();
        assert_eq!(rfc3339(&at), "2026-12-02T09:21:06.07497Z");
        let whole = NaiveDateTime::parse_from_str("2026-12-02 09:21:06", "%Y-%m-%d %H:%M:%S").unwrap();
        assert_eq!(rfc3339(&whole), "2026-12-02T09:21:06Z");
    }
}
