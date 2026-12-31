mod ui;
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Local, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Place {
    pub city: String,
    pub country: String,
    pub zone: String,
}
impl Place {
    fn label(&self) -> String {
        if self.country.is_empty() {
            self.city.clone()
        } else {
            format!("{}, {}", self.city, self.country)
        }
    }
    fn tz(&self) -> Result<Tz> {
        self.zone
            .parse()
            .map_err(|_| anyhow::anyhow!("Unknown time zone: {}", self.zone))
    }
}
fn normalize(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == '_' || c == ',' { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn catalog() -> Vec<Place> {
    include_str!("../data/locations.tsv")
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let city = f.next()?;
            let country = f.next()?;
            let zone = f.next()?;
            zone.parse::<Tz>().ok()?;
            Some(Place {
                city: city.into(),
                country: country.into(),
                zone: zone.into(),
            })
        })
        .collect()
}
fn search(db: &[Place], query: &str, limit: usize) -> Vec<Place> {
    let q = normalize(query);
    if q.is_empty() {
        return db.iter().take(limit).cloned().collect();
    }
    let mut ranked = Vec::new();
    for (i, p) in db.iter().enumerate() {
        let city = normalize(&p.city);
        let country = normalize(&p.country);
        let zone = normalize(&p.zone);
        let full = format!("{city} {country}");
        let zone_query = q.contains('/');
        let rank = if city == q || full == q || (zone_query && zone == q) {
            0
        } else if city.starts_with(&q) {
            1
        } else if country == q {
            2
        } else if full.contains(&q) || (zone_query && zone.contains(&q)) {
            3
        } else if q.split_whitespace().all(|w| full.contains(w)) {
            4
        } else {
            continue;
        };
        ranked.push((rank, i, p));
    }
    ranked.sort_by_key(|(rank, i, _)| (*rank, *i));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, p)| p.clone())
        .collect()
}
fn resolve(db: &[Place], query: &str) -> Result<Place> {
    if let Ok(tz) = query.parse::<Tz>() {
        if query.contains('/') || !db.iter().any(|p| normalize(&p.country) == normalize(query)) {
            return Ok(Place {
                city: query.to_string(),
                country: String::new(),
                zone: tz.to_string(),
            });
        }
    }
    let matches = search(db, query, 50);
    let q = normalize(query);
    let exact: Vec<_> = matches
        .iter()
        .filter(|p| normalize(&p.city) == q || normalize(&p.label()) == q)
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0].clone());
    }
    if matches.len() == 1 {
        return Ok(matches[0].clone());
    }
    if matches.is_empty() {
        bail!("No matching location for {query:?}. Try a city, country or IANA time zone.");
    }
    let choices = matches
        .iter()
        .take(8)
        .map(|p| format!("{} ({})", p.label(), p.zone))
        .collect::<Vec<_>>()
        .join("; ");
    bail!("Ambiguous location {query:?}. Use a city and country or IANA time zone. Matches: {choices}")
}
fn local_offset(now: DateTime<Utc>, home: Option<Tz>) -> i32 {
    home.map(|t| now.with_timezone(&t).offset().fix().local_minus_utc())
        .unwrap_or_else(|| now.with_timezone(&Local).offset().local_minus_utc())
}
fn offset(seconds: i32) -> String {
    let sign = if seconds < 0 { "-" } else { "+" };
    let minutes = seconds.unsigned_abs() / 60;
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}
fn local_string(now: DateTime<Utc>, home: Option<Tz>) -> String {
    match home {
        Some(t) => now
            .with_timezone(&t)
            .format("%Y-%m-%d %H:%M:%S %Z")
            .to_string(),
        None => now
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S %:z")
            .to_string(),
    }
}
#[derive(Serialize)]
struct Clock {
    location: String,
    timezone: String,
    date: String,
    time: String,
    abbreviation: String,
    utc_offset: String,
    difference: String,
}
fn clock(p: &Place, now: DateTime<Utc>, home: Option<Tz>) -> Result<Clock> {
    let d = now.with_timezone(&p.tz()?);
    let seconds = d.offset().fix().local_minus_utc();
    Ok(Clock {
        location: p.label(),
        timezone: p.zone.clone(),
        date: d.format("%Y-%m-%d").to_string(),
        time: d.format("%H:%M:%S").to_string(),
        abbreviation: d.format("%Z").to_string(),
        utc_offset: offset(seconds),
        difference: offset(seconds - local_offset(now, home)),
    })
}
fn print_clock(p: &Place, now: DateTime<Utc>, home: Option<Tz>, json: bool) -> Result<()> {
    let c = clock(p, now, home)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&c)?);
    } else {
        println!(
            "{} | {} {} {} | UTC{} | vs home {}",
            c.location, c.date, c.time, c.abbreviation, c.utc_offset, c.difference
        );
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Event {
    name: String,
    place: Place,
    start: DateTime<Utc>,
}
#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default)]
struct State {
    bookmarks: Vec<Place>,
    events: Vec<Event>,
}
impl State {
    fn load(path: &PathBuf) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(s) => Ok(serde_json::from_str(&s)
                .context("Invalid saved state; refusing to overwrite it")?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
    fn add(&mut self, p: Place) -> bool {
        if self.bookmarks.contains(&p) {
            false
        } else {
            self.bookmarks.push(p);
            true
        }
    }
}
fn state_path() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("TIMESPOT_STATE") {
        return Ok(p.into());
    }
    Ok(directories::ProjectDirs::from("", "TimeSpot", "TimeSpot")
        .context("No user data directory; set TIMESPOT_STATE")?
        .data_local_dir()
        .join("state.json"))
}
fn parse_start(s: &str, zone: Tz) -> Result<DateTime<Utc>> {
    let n = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").context("Use YYYY-MM-DD HH:MM")?;
    match zone.from_local_datetime(&n) {
        chrono::LocalResult::Single(d)=>Ok(d.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(..)=>bail!("That local time occurs twice during a daylight-saving transition; choose another time."),
        chrono::LocalResult::None=>bail!("That local time does not exist due to a daylight-saving transition."),
    }
}
fn countdown(start: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let seconds = (start - now).num_seconds();
    let n = seconds.unsigned_abs();
    let duration = format!(
        "{}d {:02}h {:02}m {:02}s",
        n / 86400,
        (n / 3600) % 24,
        (n / 60) % 60,
        n % 60
    );
    if seconds > 0 {
        format!("Starts in {duration}")
    } else {
        format!("Started {duration} ago")
    }
}
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Override your reference time zone (default: system time zone).
    #[arg(long, global = true)]
    home: Option<Tz>,
    #[command(subcommand)]
    command: Option<Command>,
}
#[derive(Subcommand)]
enum Command {
    /// Open the interactive dashboard
    Tui,
    /// Search bundled locations (city or country)
    Search {
        query: String,
        #[arg(long, default_value_t = 15)]
        limit: usize,
    },
    /// Print the time for an unambiguous city or IANA zone
    Now {
        location: String,
        #[arg(long)]
        json: bool,
    },
    /// Manage saved locations
    Bookmark {
        #[command(subcommand)]
        command: Bookmark,
    },
    /// Convert a scheduled local date and time
    Convert {
        datetime: String,
        #[arg(long)]
        from: String,
        #[arg(long, default_value = "local")]
        to: String,
    },
    /// Manage scheduled events
    Event {
        #[command(subcommand)]
        command: EventCommand,
    },
}
#[derive(Subcommand)]
enum Bookmark {
    Add { location: String },
    Remove { location: String },
    List,
}
#[derive(Subcommand)]
enum EventCommand {
    Add {
        name: String,
        #[arg(long)]
        location: String,
        #[arg(long)]
        start: String,
    },
    List,
    Remove {
        name: String,
    },
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    let db = catalog();
    let now = Utc::now();
    let home = cli.home;
    match cli.command.unwrap_or(Command::Tui) {
        Command::Search { query, limit } => {
            for p in search(&db, &query, limit) {
                println!("{}\t{}", p.label(), p.zone);
            }
        }
        Command::Now { location, json } => print_clock(&resolve(&db, &location)?, now, home, json)?,
        Command::Convert { datetime, from, to } => {
            let p = resolve(&db, &from)?;
            let start = parse_start(&datetime, p.tz()?)?;
            let result = if to.eq_ignore_ascii_case("local") {
                local_string(start, home)
            } else {
                start
                    .with_timezone(&resolve(&db, &to)?.tz()?)
                    .format("%Y-%m-%d %H:%M:%S %Z (%:z)")
                    .to_string()
            };
            println!("{} ({}) -> {result}", datetime, p.label());
        }
        cmd => {
            let path = state_path()?;
            let mut state = State::load(&path)?;
            match cmd {
                Command::Tui => ui::run(&db, &mut state, &path, home)?,
                Command::Bookmark { command } => match command {
                    Bookmark::Add { location } => {
                        let p = resolve(&db, &location)?;
                        let label = p.label();
                        if state.add(p) {
                            state.save(&path)?;
                            println!("Bookmarked {label}");
                        } else {
                            println!("Already bookmarked: {label}");
                        }
                    }
                    Bookmark::Remove { location } => {
                        let q = normalize(&location);
                        let before = state.bookmarks.len();
                        state.bookmarks.retain(|p| {
                            normalize(&p.label()) != q
                                && normalize(&p.city) != q
                                && normalize(&p.zone) != q
                        });
                        if before == state.bookmarks.len() {
                            bail!("Bookmark not found");
                        }
                        state.save(&path)?;
                        println!("Removed bookmark(s)");
                    }
                    Bookmark::List => {
                        if state.bookmarks.is_empty() {
                            println!("No bookmarks yet.");
                        }
                        for p in &state.bookmarks {
                            print_clock(p, now, home, false)?;
                        }
                    }
                },
                Command::Event { command } => match command {
                    EventCommand::Add {
                        name,
                        location,
                        start,
                    } => {
                        if state
                            .events
                            .iter()
                            .any(|e| e.name.eq_ignore_ascii_case(&name))
                        {
                            bail!("An event with that name already exists");
                        }
                        let p = resolve(&db, &location)?;
                        let start = parse_start(&start, p.tz()?)?;
                        state.events.push(Event {
                            name: name.clone(),
                            place: p,
                            start,
                        });
                        state.save(&path)?;
                        println!("Saved {name}");
                    }
                    EventCommand::List => {
                        if state.events.is_empty() {
                            println!("No events yet.");
                        }
                        for e in &state.events {
                            println!(
                                "{} | {} | {} | home {} | {}",
                                e.name,
                                e.place.label(),
                                e.start
                                    .with_timezone(&e.place.tz()?)
                                    .format("%Y-%m-%d %H:%M %Z"),
                                local_string(e.start, home),
                                countdown(e.start, now)
                            );
                        }
                    }
                    EventCommand::Remove { name } => {
                        let before = state.events.len();
                        state.events.retain(|e| !e.name.eq_ignore_ascii_case(&name));
                        if before == state.events.len() {
                            bail!("Event not found");
                        }
                        state.save(&path)?;
                        println!("Removed {name}");
                    }
                },
                _ => unreachable!(),
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokyo_and_fractional_offsets() {
        let now = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap();
        let db = catalog();
        assert_eq!(
            clock(&resolve(&db, "Tokyo").unwrap(), now, Some(chrono_tz::UTC))
                .unwrap()
                .time,
            "21:00:00"
        );
        assert_eq!(offset(20700), "+05:45");
    }
    #[test]
    fn daylight_saving() {
        let t = chrono_tz::Europe::Berlin;
        assert!(parse_start("2026-03-29 02:30", t).is_err());
        assert!(parse_start("2026-10-25 02:30", t).is_err());
        assert_eq!(
            parse_start("2026-07-01 20:00", t)
                .unwrap()
                .format("%H:%M")
                .to_string(),
            "18:00"
        );
    }
    #[test]
    fn country_search() {
        let db = catalog();
        assert!(search(&db, "Japan", 10).iter().any(|p| p.city == "Tokyo"));
        assert!(resolve(&db, "Japan").is_err());
        assert!(search(&db, "Tokyo", 100)
            .iter()
            .all(|p| normalize(&p.label()).contains("tokyo")));
    }
}
