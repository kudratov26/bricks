use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Duration, TimeZone, Utc, Weekday};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Schedule {
    Every {
        seconds: u64,
    },
    Daily {
        hour: u32,
        minute: u32,
        weekdays: Option<Vec<u32>>,
    },
    #[default]
    Manual,
}

impl Schedule {
    pub fn parse(raw: &str) -> Result<Self> {
        let raw = raw.trim();
        let lower = raw.to_ascii_lowercase();
        if lower == "manual" || lower.is_empty() {
            return Ok(Self::Manual);
        }
        if let Some(rest) = lower.strip_prefix("every ") {
            let seconds = parse_duration(rest.trim())?;
            if seconds == 0 {
                bail!("interval must be greater than zero");
            }
            return Ok(Self::Every { seconds });
        }
        if let Some(rest) = lower.strip_prefix("daily ") {
            let mut parts = rest.split_whitespace();
            let time = parts
                .next()
                .ok_or_else(|| anyhow::anyhow!("daily schedule needs HH:MM"))?;
            let (hour, minute) = time
                .split_once(':')
                .ok_or_else(|| anyhow::anyhow!("daily time must be HH:MM"))?;
            let hour: u32 = hour.parse().context("invalid hour")?;
            let minute: u32 = minute.parse().context("invalid minute")?;
            if hour > 23 || minute > 59 {
                bail!("invalid daily time {time}");
            }
            let days = parts.next();
            let weekdays = match days {
                None => None,
                Some("weekdays") => Some(vec![0, 1, 2, 3, 4]),
                Some("weekends") => Some(vec![5, 6]),
                Some(list) => {
                    let mut days = Vec::new();
                    for day in list.split(',') {
                        days.push(parse_weekday(day.trim())?);
                    }
                    days.sort_unstable();
                    days.dedup();
                    Some(days)
                }
            };
            return Ok(Self::Daily {
                hour,
                minute,
                weekdays,
            });
        }
        bail!("unknown schedule {raw:?}; use 'every 5m', 'daily 08:00 weekdays', or 'manual'")
    }

    pub fn is_due(&self, last_run: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
        match self {
            Self::Manual => false,
            Self::Every { seconds } => match last_run {
                None => true,
                Some(last) => now >= last + Duration::seconds(*seconds as i64),
            },
            Self::Daily {
                hour,
                minute,
                weekdays,
            } => {
                let weekday = now.weekday().num_days_from_monday();
                if let Some(days) = weekdays
                    && !days.contains(&weekday)
                {
                    return false;
                }
                let Some(scheduled) = Utc
                    .with_ymd_and_hms(now.year(), now.month(), now.day(), *hour, *minute, 0)
                    .single()
                else {
                    return false;
                };
                if now < scheduled {
                    return false;
                }
                match last_run {
                    None => true,
                    Some(last) => last < scheduled,
                }
            }
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Manual => "manual".to_owned(),
            Self::Every { seconds } => {
                if *seconds % 3600 == 0 {
                    format!("every {}h", seconds / 3600)
                } else if *seconds % 60 == 0 {
                    format!("every {}m", seconds / 60)
                } else {
                    format!("every {seconds}s")
                }
            }
            Self::Daily {
                hour,
                minute,
                weekdays,
            } => {
                let days = match weekdays {
                    None => "every day".to_owned(),
                    Some(days) if days == &[0, 1, 2, 3, 4] => "weekdays".to_owned(),
                    Some(days) if days == &[5, 6] => "weekends".to_owned(),
                    Some(days) => days
                        .iter()
                        .map(|day| weekday_name(*day))
                        .collect::<Vec<_>>()
                        .join(","),
                };
                format!("daily {hour:02}:{minute:02} {days}")
            }
        }
    }
}

fn parse_duration(value: &str) -> Result<u64> {
    let (number, unit) = value.split_at(
        value
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(value.len()),
    );
    let number: u64 = number
        .parse()
        .with_context(|| format!("invalid interval {value:?}"))?;
    let multiplier = match unit.trim() {
        "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
        "" => 1,
        other => bail!("unknown duration unit {other:?}"),
    };
    Ok(number * multiplier)
}

fn parse_weekday(value: &str) -> Result<u32> {
    Ok(match value {
        "mon" | "monday" => 0,
        "tue" | "tues" | "tuesday" => 1,
        "wed" | "wednesday" => 2,
        "thu" | "thur" | "thurs" | "thursday" => 3,
        "fri" | "friday" => 4,
        "sat" | "saturday" => 5,
        "sun" | "sunday" => 6,
        other => bail!("unknown weekday {other:?}"),
    })
}

fn weekday_name(day: u32) -> &'static str {
    match day {
        0 => "mon",
        1 => "tue",
        2 => "wed",
        3 => "thu",
        4 => "fri",
        5 => "sat",
        _ => "sun",
    }
}

pub fn weekday_from_chrono(weekday: Weekday) -> u32 {
    weekday.num_days_from_monday()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn parses_supported_schedules() {
        assert_eq!(
            Schedule::parse("every 5m").unwrap(),
            Schedule::Every { seconds: 300 }
        );
        assert_eq!(
            Schedule::parse("daily 08:30 weekdays").unwrap(),
            Schedule::Daily {
                hour: 8,
                minute: 30,
                weekdays: Some(vec![0, 1, 2, 3, 4])
            }
        );
        assert_eq!(Schedule::parse("manual").unwrap(), Schedule::Manual);
        assert!(Schedule::parse("daily 99:00").is_err());
        assert!(Schedule::parse("every soon").is_err());
    }

    #[test]
    fn every_schedule_obeys_last_run() {
        let schedule = Schedule::parse("every 10m").unwrap();
        let now = at(2026, 12, 3, 12, 0);
        assert!(schedule.is_due(None, now));
        assert!(!schedule.is_due(Some(at(2026, 12, 3, 11, 55)), now));
        assert!(schedule.is_due(Some(at(2026, 12, 3, 11, 45)), now));
    }

    #[test]
    fn daily_schedule_respects_weekdays_and_last_run() {
        // 2026-12-03 is a Thursday.
        let schedule = Schedule::parse("daily 08:00 weekdays").unwrap();
        assert!(schedule.is_due(None, at(2026, 12, 3, 9, 0)));
        assert!(!schedule.is_due(None, at(2026, 12, 3, 7, 0)));
        assert!(!schedule.is_due(None, at(2026, 12, 5, 9, 0))); // Saturday
        assert!(!schedule.is_due(Some(at(2026, 12, 3, 8, 5)), at(2026, 12, 3, 9, 0)));
    }
}
