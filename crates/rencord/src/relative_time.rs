//! Native relative timestamp formatting. Default behavior is the original RustCord formatter.
pub fn relative_time(secs: i64, floor: bool) -> String {
    let round = |n: f64| if floor { n.floor() } else { n.round() };
    let s = secs.unsigned_abs() as f64;
    let (m, h, d) = (s / 60.0, s / 3600.0, s / 86_400.0);
    let text = if s < 45.0 {
        "a few seconds".to_string()
    } else if s < 90.0 {
        "a minute".to_string()
    } else if m < 45.0 {
        if round(m) == 1.0 {
            "a minute".into()
        } else {
            format!("{} minutes", round(m) as i64)
        }
    } else if m < 90.0 {
        "an hour".to_string()
    } else if h < 22.0 {
        if round(h) == 1.0 {
            "an hour".into()
        } else {
            format!("{} hours", round(h) as i64)
        }
    } else if h < 36.0 {
        "a day".to_string()
    } else if d < 26.0 {
        if round(d) == 1.0 {
            "a day".into()
        } else {
            format!("{} days", round(d) as i64)
        }
    } else if d < 45.0 {
        "a month".to_string()
    } else if d < 320.0 {
        if floor && round(d / 30.4) == 1.0 {
            "a month".into()
        } else {
            format!("{} months", round(d / 30.4).max(2.0) as i64)
        }
    } else if d < 548.0 {
        "a year".to_string()
    } else {
        {
            let years = round(d / 365.0) as i64;
            if years == 1 {
                "a year".into()
            } else {
                format!("{years} years")
            }
        }
    };
    if secs > 0 {
        format!("in {text}")
    } else {
        format!("{text} ago")
    }
}
