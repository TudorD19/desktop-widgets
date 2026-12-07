//! Reads iCalendar (.ics) files, like the "secret address" Google Calendar gives you,
//! and works out which events happen in a date range, including repeating events.

use chrono::{DateTime, Duration, Local, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use std::collections::{HashMap, HashSet};

/// One line of an .ics file, like `DTSTART;TZID=Europe/London:20250101T090000`.
#[derive(Debug, Clone)]
struct Prop {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Prop {
    fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, Default)]
struct RawEvent {
    props: Vec<Prop>,
}

impl RawEvent {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> + 'a {
        self.props.iter().filter(move |p| p.name == name)
    }
    fn text(&self, name: &str) -> String {
        self.get(name).map(|p| unescape(&p.value)).unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub name: Option<String>,
    events: Vec<RawEvent>,
}

/// A single happening of an event.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub title: String,
    pub location: String,
    /// Milliseconds since 1970.
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
}

/// Joins "folded" lines (long lines are split, and the next line starts with a space).
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        if !line.is_empty() {
            lines.push(line.to_string());
        }
    }
    lines
}

fn parse_line(line: &str) -> Option<Prop> {
    // Find the first ':' that is not inside "quotes" (parameter values can contain ':').
    let mut in_quotes = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((k.trim().to_ascii_uppercase(), v.trim().trim_matches('"').to_string()))
        })
        .collect();
    Some(Prop { name, params, value: value.to_string() })
}

/// Turns `\n`, `\,` and friends back into normal text.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

pub fn parse(text: &str) -> Result<Calendar, String> {
    if !text.contains("BEGIN:VCALENDAR") {
        return Err("not a calendar".into());
    }
    let mut name = None;
    let mut events = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<RawEvent> = None;
    for line in unfold(text) {
        let Some(p) = parse_line(&line) else { continue };
        match p.name.as_str() {
            "BEGIN" => {
                let what = p.value.trim().to_ascii_uppercase();
                if what == "VEVENT" && stack.last().map(String::as_str) == Some("VCALENDAR") {
                    current = Some(RawEvent::default());
                }
                stack.push(what);
            }
            "END" => {
                let what = p.value.trim().to_ascii_uppercase();
                if what == "VEVENT" && stack.len() == 2 {
                    if let Some(ev) = current.take() {
                        events.push(ev);
                    }
                }
                // Pop back to the matching BEGIN (tolerates sloppy files).
                if let Some(pos) = stack.iter().rposition(|s| *s == what) {
                    stack.truncate(pos);
                }
            }
            _ => {
                let depth_ok = stack.len() == 2 && stack[1] == "VEVENT";
                if depth_ok {
                    if let Some(ev) = current.as_mut() {
                        ev.props.push(p);
                    }
                } else if stack.len() == 1 && p.name == "X-WR-CALNAME" && name.is_none() {
                    let n = unescape(&p.value);
                    if !n.is_empty() {
                        name = Some(n);
                    }
                }
            }
        }
    }
    Ok(Calendar { name, events })
}

// ---------------------------------------------------------------- dates & times

#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    /// An all-day date.
    Date(NaiveDate),
    /// A time in a specific time zone (UTC included).
    Zoned(NaiveDateTime, Tz),
    /// A "floating" time: the same clock time wherever you are, so we use this computer's time zone.
    Floating(NaiveDateTime),
}

impl When {
    fn tz(&self) -> Tz {
        match self {
            When::Zoned(_, tz) => *tz,
            _ => Tz::LOCAL,
        }
    }
    fn to_datetime(self) -> DateTime<Tz> {
        match self {
            When::Date(d) => resolve(Tz::LOCAL, d.and_time(NaiveTime::MIN)),
            When::Zoned(n, tz) => resolve(tz, n),
            When::Floating(n) => resolve(Tz::LOCAL, n),
        }
    }
}

/// Turns a clock time into a real moment, even on daylight-saving change days.
fn resolve(tz: Tz, n: NaiveDateTime) -> DateTime<Tz> {
    match tz.from_local_datetime(&n) {
        LocalResult::Single(d) => d,
        LocalResult::Ambiguous(a, _) => a,
        // The clock skipped this time (spring forward): use one hour later.
        LocalResult::None => match tz.from_local_datetime(&(n + Duration::hours(1))) {
            LocalResult::Single(d) | LocalResult::Ambiguous(d, _) => d,
            LocalResult::None => tz.from_utc_datetime(&n),
        },
    }
}

fn parse_naive(value: &str) -> Option<(NaiveDateTime, bool)> {
    let v = value.trim();
    let (v, utc) = match v.strip_suffix('Z').or_else(|| v.strip_suffix('z')) {
        Some(rest) => (rest, true),
        None => (v, false),
    };
    let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    Some((n, utc))
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y%m%d").ok()
}

fn parse_value(value: &str, tzid: Option<&str>, is_date: bool) -> Option<When> {
    let v = value.trim();
    if is_date || (v.len() == 8 && !v.contains('T')) {
        return parse_date(v).map(When::Date);
    }
    let (n, utc) = parse_naive(v)?;
    if utc {
        return Some(When::Zoned(n, Tz::UTC));
    }
    match tzid.and_then(find_tz) {
        Some(tz) => Some(When::Zoned(n, tz)),
        None => Some(When::Floating(n)),
    }
}

fn parse_prop_when(p: &Prop) -> Option<When> {
    let is_date = p.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    parse_value(&p.value, p.param("TZID"), is_date)
}

/// Some properties (EXDATE, RDATE) hold several comma-separated values.
fn parse_prop_list(p: &Prop) -> Vec<When> {
    if p.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("PERIOD")) {
        return Vec::new();
    }
    let is_date = p.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    p.value.split(',').filter_map(|v| parse_value(v, p.param("TZID"), is_date)).collect()
}

/// Finds a time zone from a calendar's TZID: normal names like "America/Chicago",
/// odd prefixed ones like "/mozilla.org/20050126_1/Europe/London", and Windows/Outlook
/// names like "Pacific Standard Time".
fn find_tz(tzid: &str) -> Option<Tz> {
    let id = tzid.trim().trim_matches('"');
    if id.eq_ignore_ascii_case("UTC") || id.eq_ignore_ascii_case("GMT") || id == "Z" || id.eq_ignore_ascii_case("Etc/UTC") {
        return Some(Tz::UTC);
    }
    if let Ok(tz) = id.parse::<chrono_tz::Tz>() {
        return Some(Tz::Tz(tz));
    }
    // Try dropping leading path parts: "/a/b/Europe/London" -> "Europe/London".
    let parts: Vec<&str> = id.split('/').filter(|s| !s.is_empty()).collect();
    for i in 1..parts.len() {
        if let Ok(tz) = parts[i..].join("/").parse::<chrono_tz::Tz>() {
            return Some(Tz::Tz(tz));
        }
    }
    WINDOWS_ZONES
        .iter()
        .find(|(win, _)| win.eq_ignore_ascii_case(id))
        .and_then(|(_, iana)| iana.parse::<chrono_tz::Tz>().ok())
        .map(Tz::Tz)
}

/// Windows time zone names (used by Outlook) and their standard names.
const WINDOWS_ZONES: &[(&str, &str)] = &[
    ("Dateline Standard Time", "Etc/GMT+12"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Pacific Standard Time (Mexico)", "America/Tijuana"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Mountain Standard Time", "America/Denver"),
    ("Mountain Standard Time (Mexico)", "America/Mazatlan"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("Canada Central Standard Time", "America/Regina"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("Eastern Standard Time", "America/New_York"),
    ("Eastern Standard Time (Mexico)", "America/Cancun"),
    ("US Eastern Standard Time", "America/Indianapolis"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("SA Western Standard Time", "America/La_Paz"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("Greenland Standard Time", "America/Godthab"),
    ("UTC", "Etc/UTC"),
    ("Coordinated Universal Time", "Etc/UTC"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Jordan Standard Time", "Asia/Amman"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("E. Africa Standard Time", "Africa/Nairobi"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Afghanistan Standard Time", "Asia/Kabul"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("India Standard Time", "Asia/Kolkata"),
    ("Sri Lanka Standard Time", "Asia/Colombo"),
    ("Nepal Standard Time", "Asia/Katmandu"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Myanmar Standard Time", "Asia/Rangoon"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("AUS Central Standard Time", "Australia/Darwin"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("Tasmania Standard Time", "Australia/Hobart"),
    ("West Pacific Standard Time", "Pacific/Port_Moresby"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Fiji Standard Time", "Pacific/Fiji"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
];

/// Reads durations like "PT1H30M", "P1D" or "P2W".
fn parse_duration(s: &str) -> Option<Duration> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut num = String::new();
    let mut in_time = false;
    for c in s.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            _ => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match (c, in_time) {
                    ('W', false) => Duration::weeks(n),
                    ('D', false) => Duration::days(n),
                    ('H', true) => Duration::hours(n),
                    ('M', true) => Duration::minutes(n),
                    ('S', true) => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    if !num.is_empty() {
        return None;
    }
    Some(if neg { -total } else { total })
}

/// Local midnight at the start of a date, in milliseconds.
fn local_midnight_ms(d: NaiveDate) -> i64 {
    resolve(Tz::LOCAL, d.and_time(NaiveTime::MIN)).timestamp_millis()
}

fn local_date(ms: i64) -> NaiveDate {
    Local.timestamp_millis_opt(ms).single().map(|d| d.date_naive()).unwrap_or_default()
}

/// How long an event lasts.
#[derive(Debug, Clone, Copy)]
enum Length {
    Days(i64),
    Exact(Duration),
}

impl Calendar {
    /// All events (and repeats) that overlap `from_ms..to_ms`.
    pub fn occurrences(&self, from_ms: i64, to_ms: i64) -> Vec<Occurrence> {
        // Changed or cancelled single repeats ("RECURRENCE-ID") replace the normal repeat.
        let mut overridden: HashMap<String, HashSet<i64>> = HashMap::new();
        for ev in &self.events {
            if let (Some(rid), Some(uid)) = (ev.get("RECURRENCE-ID"), ev.get("UID")) {
                if let Some(w) = parse_prop_when(rid) {
                    overridden.entry(uid.value.clone()).or_default().insert(w.to_datetime().timestamp_millis());
                }
            }
        }
        let mut out = Vec::new();
        for ev in &self.events {
            self.expand(ev, from_ms, to_ms, &overridden, &mut out);
        }
        out
    }

    fn expand(
        &self,
        ev: &RawEvent,
        from_ms: i64,
        to_ms: i64,
        overridden: &HashMap<String, HashSet<i64>>,
        out: &mut Vec<Occurrence>,
    ) {
        if ev.get("STATUS").is_some_and(|s| s.value.trim().eq_ignore_ascii_case("CANCELLED")) {
            return;
        }
        let Some(start) = ev.get("DTSTART").and_then(parse_prop_when) else { return };
        let all_day = matches!(start, When::Date(_));
        let length = match (ev.get("DTEND").and_then(parse_prop_when), ev.get("DURATION")) {
            (Some(When::Date(end)), _) if all_day => {
                let When::Date(s) = start else { unreachable!() };
                Length::Days((end - s).num_days().max(1))
            }
            (Some(end), _) if !all_day => {
                Length::Exact((end.to_datetime() - start.to_datetime()).max(Duration::zero()))
            }
            (_, Some(d)) => match parse_duration(&d.value) {
                Some(d) if all_day => Length::Days(d.num_days().max(1)),
                Some(d) => Length::Exact(d.max(Duration::zero())),
                None if all_day => Length::Days(1),
                None => Length::Exact(Duration::zero()),
            },
            _ if all_day => Length::Days(1),
            _ => Length::Exact(Duration::zero()),
        };
        let end_of = |start_ms: i64| -> i64 {
            match length {
                Length::Days(n) => local_midnight_ms(local_date(start_ms) + Duration::days(n)),
                Length::Exact(d) => start_ms + d.num_milliseconds(),
            }
        };
        let title = {
            let t = ev.text("SUMMARY");
            if t.is_empty() { "(No title)".to_string() } else { t }
        };
        let location = ev.text("LOCATION");
        let skip = ev.get("UID").and_then(|u| overridden.get(&u.value));
        let is_override = ev.get("RECURRENCE-ID").is_some();

        let mut push = |start_ms: i64| {
            if !is_override && skip.is_some_and(|s| s.contains(&start_ms)) {
                return;
            }
            let end_ms = end_of(start_ms);
            // Overlaps the range? (Events with no length count if they start inside it.)
            let overlaps = start_ms < to_ms && (end_ms > from_ms || (end_ms == start_ms && start_ms >= from_ms));
            if overlaps {
                out.push(Occurrence {
                    title: title.clone(),
                    location: location.clone(),
                    start: start_ms,
                    end: end_ms,
                    all_day,
                });
            }
        };

        let dt_start = start.to_datetime();
        let exdates: Vec<DateTime<Tz>> =
            ev.all("EXDATE").flat_map(parse_prop_list).map(When::to_datetime).collect();
        let rdates: Vec<DateTime<Tz>> = ev.all("RDATE").flat_map(parse_prop_list).map(When::to_datetime).collect();
        let rrule_prop = if is_override { None } else { ev.get("RRULE") };

        let Some(rule) = rrule_prop else {
            // Not repeating (apart from any extra RDATE dates).
            let mut starts = vec![dt_start];
            starts.extend(rdates);
            for s in starts {
                if !exdates.contains(&s) {
                    push(s.timestamp_millis());
                }
            }
            return;
        };

        match build_rule(&rule.value, start) {
            Some(set) => {
                let longest = match length {
                    Length::Days(n) => Duration::days(n + 1),
                    Length::Exact(d) => d,
                };
                let after = Utc
                    .timestamp_millis_opt(from_ms)
                    .single()
                    .map(|d| d - longest - Duration::milliseconds(1))
                    .map(|d| d.with_timezone(&Tz::UTC));
                let before = Utc.timestamp_millis_opt(to_ms).single().map(|d| d.with_timezone(&Tz::UTC));
                let (Some(after), Some(before)) = (after, before) else { return };
                let set = set.set_exdates(exdates).set_rdates(rdates).after(after).before(before);
                for d in set.all(1000).dates {
                    push(d.timestamp_millis());
                }
            }
            None => {
                // A repeat rule we can't understand: show at least the first time.
                if !exdates.contains(&dt_start) {
                    push(dt_start.timestamp_millis());
                }
            }
        }
    }
}

/// Builds the repeat rule. UNTIL is handled here because calendars write it in
/// several ways that the rrule library is strict about.
fn build_rule(rule: &str, start: When) -> Option<RRuleSet> {
    let dt_start = start.to_datetime();
    let mut until: Option<DateTime<Tz>> = None;
    let mut parts = Vec::new();
    for part in rule.trim().trim_start_matches("RRULE:").split(';').filter(|p| !p.trim().is_empty()) {
        let (k, v) = part.split_once('=')?;
        if k.trim().eq_ignore_ascii_case("UNTIL") {
            let w = parse_value(v, None, false)?;
            let moment = match w {
                // A date-only UNTIL includes that whole day.
                When::Date(d) => resolve(start.tz(), d.and_hms_opt(23, 59, 59)?),
                When::Floating(n) => resolve(start.tz(), n),
                When::Zoned(..) => w.to_datetime(),
            };
            until = Some(moment);
        } else {
            parts.push(part.trim().to_string());
        }
    }
    let mut rrule: RRule<Unvalidated> = parts.join(";").parse().ok()?;
    if let Some(u) = until {
        if u < dt_start {
            return None;
        }
        // The library wants UNTIL in UTC, or in the same "local" zone as the start.
        let u = if dt_start.timezone().is_local() { u.with_timezone(&Tz::LOCAL) } else { u.with_timezone(&Tz::UTC) };
        rrule = rrule.until(u);
    }
    rrule.build(dt_start).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(s: &str) -> i64 {
        DateTime::parse_from_rfc3339(s).unwrap().timestamp_millis()
    }

    const ICS: &str = "BEGIN:VCALENDAR\r
VERSION:2.0\r
X-WR-CALNAME:My Calendar\r
BEGIN:VTIMEZONE\r
TZID:America/Chicago\r
BEGIN:STANDARD\r
DTSTART:19701101T020000\r
END:STANDARD\r
END:VTIMEZONE\r
BEGIN:VEVENT\r
UID:once@x\r
DTSTART:20261208T150000Z\r
DTEND:20261208T160000Z\r
SUMMARY:Dentist\\, downtown\r
LOCATION:Main St\r
BEGIN:VALARM\r
SUMMARY:Alarm should be ignored\r
END:VALARM\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:weekly@x\r
DTSTART;TZID=America/Chicago:20261201T090000\r
DTEND;TZID=America/Chicago:20261201T093000\r
RRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T150000Z\r
EXDATE;TZID=America/Chicago:20261215T090000\r
SUMMARY:Standup with a very long title that gets folded onto\r
  the next line\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:weekly@x\r
RECURRENCE-ID;TZID=America/Chicago:20261208T090000\r
DTSTART;TZID=America/Chicago:20261208T110000\r
DTEND;TZID=America/Chicago:20261208T113000\r
SUMMARY:Standup (moved)\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:allday@x\r
DTSTART;VALUE=DATE:20261209\r
DTEND;VALUE=DATE:20261211\r
SUMMARY:Trip\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:cancelled@x\r
DTSTART:20261208T170000Z\r
STATUS:CANCELLED\r
SUMMARY:Cancelled\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:daily@x\r
DTSTART:20261130T120000Z\r
DURATION:PT45M\r
RRULE:FREQ=DAILY;COUNT=10\r
SUMMARY:Daily\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:yearly@x\r
DTSTART;VALUE=DATE:20101210\r
RRULE:FREQ=YEARLY\r
SUMMARY:Birthday\r
END:VEVENT\r
END:VCALENDAR\r
";

    #[test]
    fn reads_name_and_events() {
        let cal = parse(ICS).unwrap();
        assert_eq!(cal.name.as_deref(), Some("My Calendar"));
        assert_eq!(cal.events.len(), 7);
        assert!(parse("<html></html>").is_err());
    }

    #[test]
    fn expands_repeats_overrides_and_exceptions() {
        let cal = parse(ICS).unwrap();
        let from = ms("2026-12-07T00:00:00Z");
        let to = ms("2026-12-31T00:00:00Z");
        let occ = cal.occurrences(from, to);
        let titled = |t: &str| occ.iter().filter(|o| o.title.starts_with(t)).collect::<Vec<_>>();

        let once = titled("Dentist");
        assert_eq!(once.len(), 1);
        assert_eq!(once[0].title, "Dentist, downtown");
        assert_eq!(once[0].location, "Main St");
        assert_eq!(once[0].end - once[0].start, 3_600_000);

        // Weekly on Tuesdays Dec 1..22, minus the 15th (EXDATE), with the 8th moved to 11:00.
        let standup: Vec<i64> = titled("Standup with").iter().map(|o| o.start).collect();
        assert_eq!(standup, vec![ms("2026-12-22T09:00:00-06:00")]);
        assert_eq!(titled("Standup with")[0].title, "Standup with a very long title that gets folded onto the next line");
        let moved = titled("Standup (moved)");
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].start, ms("2026-12-08T11:00:00-06:00"));

        assert!(titled("Cancelled").is_empty());
        assert!(titled("Alarm").is_empty());

        // Daily x10 from Nov 30: Dec 7, 8 and 9 fall in the range.
        let daily = titled("Daily");
        assert_eq!(daily.len(), 3);
        assert_eq!(daily[0].end - daily[0].start, 45 * 60_000);

        let bday = titled("Birthday");
        assert_eq!(bday.len(), 1);
        assert!(bday[0].all_day);
        assert_eq!(local_date(bday[0].start), NaiveDate::from_ymd_opt(2026, 12, 10).unwrap());

        let trip = titled("Trip");
        assert_eq!(trip.len(), 1);
        assert_eq!(local_date(trip[0].end), NaiveDate::from_ymd_opt(2026, 12, 11).unwrap());
    }

    #[test]
    fn date_only_until_and_bad_rules() {
        let ics = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:a\nDTSTART;VALUE=DATE:20261201\nRRULE:FREQ=DAILY;UNTIL=20261203\nSUMMARY:Short\nEND:VEVENT\nBEGIN:VEVENT\nUID:b\nDTSTART:20261201T100000Z\nRRULE:FREQ=NONSENSE\nSUMMARY:Broken\nEND:VEVENT\nEND:VCALENDAR\n";
        let cal = parse(ics).unwrap();
        let occ = cal.occurrences(ms("2026-11-01T00:00:00Z"), ms("2027-01-01T00:00:00Z"));
        assert_eq!(occ.iter().filter(|o| o.title == "Short").count(), 3);
        // A rule we can't read still shows the first time.
        assert_eq!(occ.iter().filter(|o| o.title == "Broken").count(), 1);
    }

    #[test]
    fn time_zone_names() {
        assert_eq!(find_tz("America/New_York"), Some(Tz::Tz(chrono_tz::America::New_York)));
        assert_eq!(find_tz("/mozilla.org/20050126_1/Europe/London"), Some(Tz::Tz(chrono_tz::Europe::London)));
        assert_eq!(find_tz("Pacific Standard Time"), Some(Tz::Tz(chrono_tz::America::Los_Angeles)));
        assert_eq!(find_tz("Nowhere/Special"), None);
        for (_, iana) in WINDOWS_ZONES {
            assert!(iana.parse::<chrono_tz::Tz>().is_ok(), "{iana}");
        }
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("P1D"), Some(Duration::days(1)));
        assert_eq!(parse_duration("P2W"), Some(Duration::weeks(2)));
        assert_eq!(parse_duration("P1DT2H"), Some(Duration::hours(26)));
        assert_eq!(parse_duration("-PT15M"), Some(Duration::minutes(-15)));
        assert_eq!(parse_duration("garbage"), None);
    }
}
