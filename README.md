# TimeSpot

TimeSpot is an offline-first Rust world clock for livestream viewers, esports fans, travelers and anyone coordinating across time zones.

![TimeSpot terminal dashboard searches for Japan, bookmarks Tokyo, and selects a scheduled community livestream with live local time and countdown](docs/images/demo.gif)

## Screenshots

**Find a city** — Type a location and see its current local date, time, UTC offset and difference from home.

![Japan search results with Tokyo selected beside a live Japanese clock and home time in the TimeSpot dashboard](docs/images/search.png)

**Save your favorites** — Press Enter to bookmark a location and see it alongside your saved live clocks.

![Tokyo added to the bookmarks panel alongside clocks for London and Seoul](docs/images/bookmarks.png)

**Track an event** — Select a saved event to see the venue time and a live countdown.

![Community livestream selected in the events panel with its Tokyo time and countdown visible](docs/images/events.png)

*Captured from TimeSpot v0.1.0, running the actual compiled Rust binary in a terminal emulator. The home time zone is explicitly set to Europe/Berlin; London and Seoul bookmarks were seeded via the CLI. The community livestream is a fictional event entered through the normal CLI. Clocks use the real system clock; no screen, measured performance, or clock was simulated.*

## Why TimeSpot?

Ever watched a live event and wondered what time it is at the venue? TimeSpot shows the answer in your terminal, with no browser tabs, accounts, API keys or runtime network requests.

- Live clock with local date, time zone, UTC offset and difference from your reference time.
- Search a bundled catalog of approximately 5,000 cities and national capitals by city/country, including accent-insensitive matching.
- Persistent bookmarks and multiple live clocks.
- Schedule events in venue-local time and track their countdowns.
- Convert scheduled times between locations with daylight-saving-aware rules.
- JSON output for shell scripts.

## Install

You need a current stable Rust toolchain from [rustup](https://rustup.rs/). The first build downloads dependencies; the resulting executable works offline.

```sh
git clone https://github.com/johlem/timespot-cli.git
cd timespot-cli
cargo install --path . --locked
timespot
```

This repository may require GitHub authentication to clone. If Cargo's bin directory is not on your PATH, use `cargo run --locked --` followed by the same arguments. For a local binary:

```sh
cargo build --release --locked
./target/release/timespot
```

On Windows use PowerShell and `.\target\release\timespot.exe`. macOS, Linux and Windows are CI targets; the visual demo was captured on Linux.

## Quick start

Launch the interactive dashboard:

```sh
timespot
timespot --home Europe/Berlin
```

Search for Tokyo, press Enter to bookmark, then use Tab to browse your bookmarks and events. Your system time zone is the default home reference; `--home` overrides it for the current command.

### Keyboard controls

| Key | Action |
| --- | --- |
| Type | Search by city or country while the search field is focused |
| Up / Down | Select a result, bookmark or event |
| Enter | Bookmark the selected location |
| Tab / Shift+Tab | Cycle search, results, bookmarks and events |
| Backspace / Ctrl+U | Edit / clear search |
| / | Return to search and clear input from another panel |
| Delete | Remove selected bookmark or event |
| Esc / Ctrl+C | Quit |
| q | Quit when search field is not focused |

Recommended terminal size: at least 65 columns × 26 rows. A larger window provides more room for bookmarks and long location labels.

## CLI reference

```sh
timespot --help
timespot --version
timespot tui
timespot search Japan --limit 10
timespot now Tokyo
timespot now "London, United Kingdom" --json
timespot now Asia/Kathmandu
timespot --home Europe/Berlin now Seoul
```

A bare city name must be unambiguous. For ambiguous names (e.g. London), use the full city and country or an IANA zone. Country searches can return multiple cities; TimeSpot does not silently assume one zone for the whole country. Exact IANA zone names are supported by CLI clock and conversion commands, even when a city is missing from the catalog.

### Bookmarks

```sh
timespot bookmark add Tokyo
timespot bookmark add "London, United Kingdom"
timespot bookmark list
timespot bookmark remove Tokyo
```

The same saved locations appear in the TUI. Duplicate identical bookmarks are ignored. Removal by a bare city or zone removes all matching saved bookmarks; use the full city/country label for precision.

### Convert an event time

```sh
timespot convert "2027-01-15 20:00" --from Tokyo --to Europe/Berlin
timespot convert "2027-01-15 20:00" --from Tokyo --to local
```

Always supply the date: time-zone differences can change with daylight saving. The input format is `YYYY-MM-DD HH:MM` (24-hour). Nonexistent and ambiguous local wall times during DST transitions are rejected rather than guessed. The `local` target uses the system time zone or the `--home` override.

### Events

```sh
timespot event add "Community livestream" --location Tokyo --start "2027-01-15 20:00"
timespot event list
timespot event remove "Community livestream"
```

Events use the specified venue's local time and store the resulting UTC instant. The list prints venue time, home time and a countdown or elapsed time. Start the dashboard and Tab to Events for a live countdown. Events are manually scheduled; TimeSpot does not query livestream services or send background reminders yet.

## Configuration and privacy

Bookmarks and events are stored in a local JSON file under the platform's user data directory, as resolved by the Rust `directories` crate. To choose another file:

```sh
TIMESPOT_STATE=./my-timespot.json timespot
```

PowerShell:

```powershell
$env:TIMESPOT_STATE = "my-timespot.json"
timespot
```

There is no telemetry, account or runtime network access. The system clock must be set accurately. A corrupted JSON file is reported instead of silently overwritten. Run one writing instance per state file to avoid concurrent state updates.

## Location data and time-zone accuracy

The bundled [location catalog](data/README.md) is derived from GeoNames (CC BY 4.0). Smaller cities, alternative names and some administrative areas may be absent. Search supports case-insensitive, accent-insensitive city/country matching, not full geocoding. The compiled IANA time-zone rules are provided by chrono-tz; update dependencies and rebuild when rules change.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```

See [developer and capture guide](docs/DEVELOPMENT.md) for architecture, catalog updates, screenshots and contribution guidance.

## Roadmap

- More location records and alternate city spellings.
- Interactive event creation and editing.
- Event reminders, configurable clock formats and themes.
- More packaging options and downloadable release artifacts.

## License

Code: MIT. Location dataset: CC BY 4.0 with [GeoNames attribution](data/README.md).
