//! Calendar occurrences are indexed from the original anchor, never from a
//! clamped month end. Seek logarithmically even after years of missed minutes.
use super::{Error, Result};
use jiff::{Span, Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "type", rename_all = "snake_case")]
pub enum Trigger {
    Once {
        at: String,
    },
    Every {
        anchor: String,
        zone: String,
        unit: Unit,
        interval: u32,
    },
}

fn instant(raw: &str) -> Result<i64> {
    let t = OffsetDateTime::parse(raw, &Rfc3339).map_err(|_| Error::Invalid)?;
    if !matches!(raw.as_bytes().get(10), Some(b'T' | b't'))
        || raw
            .split_once('.')
            .is_some_and(|(_, frac)| frac.bytes().take_while(u8::is_ascii_digit).count() > 3)
        || raw.ends_with("-00:00")
        || t.year() < 1970
        || t.unix_timestamp() < 0
        || t.nanosecond() % 1_000_000 != 0
        || raw.contains(":60")
    {
        return Err(Error::Invalid);
    }
    Ok((t.unix_timestamp_nanos() / 1_000_000) as i64)
}
impl Trigger {
    pub(crate) fn first(&self) -> Result<i64> {
        match self {
            Self::Once { at } => instant(at),
            Self::Every {
                anchor,
                zone,
                interval,
                ..
            } => {
                if !(1..=10000).contains(interval)
                    || zone.len() > 128
                    || !(zone == "UTC" || zone.contains('/'))
                {
                    return Err(Error::Invalid);
                }
                let z = TimeZone::get(zone).map_err(|_| Error::Invalid)?;
                let ms = instant(anchor)?;
                let ts = Timestamp::from_millisecond(ms).map_err(|_| Error::Invalid)?;
                let parsed = OffsetDateTime::parse(anchor, &Rfc3339).map_err(|_| Error::Invalid)?;
                if z.to_offset(ts).seconds() != parsed.offset().whole_seconds()
                    || z.to_ambiguous_timestamp(z.to_datetime(ts)).earlier().ok() != Some(ts)
                {
                    return Err(Error::Invalid);
                }
                Ok(ms)
            }
        }
    }
    pub(crate) fn after(&self, ms: i64) -> Result<Option<i64>> {
        let start = self.first()?;
        if start > ms {
            return Ok(Some(start));
        }
        let Self::Every {
            zone,
            unit,
            interval,
            ..
        } = self
        else {
            return Ok(None);
        };
        let z = TimeZone::get(zone).map_err(|_| Error::Invalid)?;
        let anchor = z.to_datetime(Timestamp::from_millisecond(start).map_err(|_| Error::Invalid)?);
        let nth = |i: i64| -> Option<i64> {
            let n = i.checked_mul(i64::from(*interval))?;
            let span = Span::new();
            match unit {
                Unit::Minute | Unit::Hour => {
                    let delta = if matches!(unit, Unit::Hour) {
                        3600000
                    } else {
                        60000
                    };
                    let at = start.checked_add(n.checked_mul(delta)?)?;
                    Timestamp::from_millisecond(at).ok().map(|_| at)
                }
                _ => {
                    let span = match unit {
                        Unit::Day => span.try_days(n),
                        Unit::Week => span.try_weeks(n),
                        Unit::Month => span.try_months(n),
                        _ => span.try_years(n),
                    }
                    .ok()?;
                    let local = anchor.checked_add(span).ok()?;
                    // Compatible shifts gaps forward and selects the earlier fold.
                    z.to_ambiguous_timestamp(local)
                        .compatible()
                        .ok()
                        .map(|ts| ts.as_millisecond())
                }
            }
        };
        let (mut lo, mut hi) = (0, 1);
        while nth(hi).is_some_and(|x| x <= ms) {
            lo = hi;
            hi *= 2;
        }
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if nth(mid).is_some_and(|x| x <= ms) {
                lo = mid
            } else {
                hi = mid
            }
        }
        Ok(nth(hi))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offset_must_not_push_the_instant_before_the_epoch() {
        assert!(instant("1970-01-01T00:00:00+01:00").is_err());
        assert_eq!(instant("1970-01-01T01:00:00+01:00").unwrap(), 0);
    }
    #[test]
    fn anchored_calendar() {
        for (unit, anchor, expected) in [
            (Unit::Minute, "2026-01-01T00:00:00Z", "2026-01-01T00:01:00Z"),
            (Unit::Hour, "2026-01-01T00:00:00Z", "2026-01-01T01:00:00Z"),
            (
                Unit::Day,
                "2026-03-28T01:30:00Z",
                "2026-03-29T02:30:00+01:00",
            ),
            (
                Unit::Day,
                "2026-10-24T01:30:00+01:00",
                "2026-10-25T01:30:00+01:00",
            ),
            (
                Unit::Week,
                "2026-03-24T12:00:00Z",
                "2026-03-31T12:00:00+01:00",
            ),
            (Unit::Month, "2026-01-31T12:00:00Z", "2026-02-28T12:00:00Z"),
            (Unit::Year, "2024-02-29T12:00:00Z", "2025-02-28T12:00:00Z"),
        ] {
            let t = Trigger::Every {
                unit,
                anchor: anchor.into(),
                zone: "Europe/London".into(),
                interval: 1,
            };
            assert_eq!(
                t.after(t.first().unwrap()).unwrap(),
                Some(instant(expected).unwrap())
            );
            if matches!(unit, Unit::Month) {
                assert_eq!(
                    t.after(instant(expected).unwrap()).unwrap(),
                    Some(instant("2026-03-31T12:00:00+01:00").unwrap())
                );
            }
            if matches!(unit, Unit::Year) {
                assert_eq!(
                    t.after(instant("2027-03-01T00:00:00Z").unwrap()).unwrap(),
                    Some(instant("2028-02-29T12:00:00Z").unwrap())
                );
            }
        }
        for at in [
            "2026-02-28T00:00:00",
            "2026-02-29T00:00:00Z",
            "2026-12-01T00:00:00-00:00",
            "2026-01-01T00:00:00.0005Z",
            "2026-01-01T00:00:00.0000Z",
            "2026-01-01 00:00:00Z",
        ] {
            assert!(instant(at).is_err())
        }
    }
}
