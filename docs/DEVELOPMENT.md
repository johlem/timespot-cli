# Developer and documentation guide

## Architecture

- `src/main.rs`: Clap CLI, offline catalog, normalized search, chrono/chrono-tz time calculations, persisted JSON state, event conversion and unit tests.
- `src/ui.rs`: Ratatui/Crossterm keyboard-driven dashboard; uses the same search, clock and state functions as the CLI.
- `data/locations.tsv`: compiled-in offline catalog. See [attribution and regeneration](../data/README.md).
- `scripts/update_locations.py`: reproducible GeoNames catalog generation.
- `scripts/capture.py`: actual terminal recording via a pseudo-terminal, xterm.js and Chromium.
- `.github/workflows/ci.yml`: build, formatting, lint and tests on Linux, macOS and Windows.

Times are calculated from UTC instants, never from a hard-coded offset. Event input is converted through the location's IANA zone before being saved. Bookmarks persist their city/country/zone records. When possible, new features should share the same domain functions between CLI and TUI.

## Reproduce the documentation visuals

On Linux, build the exact version you want to document:

```sh
cargo build --locked
python3 -m pip install playwright pillow
npm install --prefix .capture @xterm/xterm
python3 scripts/capture.py --xterm .capture/node_modules/@xterm/xterm
```

Use a Chromium installation at `/usr/bin/chromium`, or supply `--chromium /path/to/chromium`. The script starts the compiled executable in a real pseudo-terminal, sends normal keystrokes, and captures the resulting display via a real xterm.js terminal emulator. The script seeds bookmarks and one fictional event using actual CLI commands, using a temporary state file and explicit reference zone. No changes to the application or its time source are needed.

Scenario: open dashboard → type Japan → inspect Tokyo clock → bookmark → select event. The GIF is approximately 14.5 seconds and shows actual app output. The script uses stable output names in `docs/images/` and checks the GIF is under 3 MB and PNGs are each under 500 KB.

Before committing:
- Build the current version and inspect each screenshot and every animation frame for secrets or private information.
- Check real app output, readability, and captions; describe any simulated external input.
- Keep one demo GIF and 2–5 screenshots at the top of the README.
- Use descriptive alt text and avoid representing test inputs as real-world events or performance benchmarks.
- Check sizes and verify links after pushing.

## Contributing

Run formatting, lint and tests before opening a PR. Include tests for location ambiguity, fractional offsets and daylight-saving transitions when touching the clock engine. Update the README and real-app captures when the interface changes. Never commit user state or generated credentials.

The current state format is simple JSON and has no concurrency lock. Avoid parallel writes to the same state file.


## Automated releases

The [release workflow](../.github/workflows/release.yml) packages Linux x86_64 (statically linked musl), Windows x86_64, macOS Intel and macOS Apple Silicon using GitHub-hosted runners. Each job tests, lints, builds and smoke-tests the executable for its own target. The publish job waits for all four builds, collects archives, creates `SHA256SUMS` and creates a GitHub Release. It does not publish partial builds or overwrite an existing release.

To publish a new stable version:

1. Update the package version in `Cargo.toml`, refresh `Cargo.lock` with Cargo, and commit both.
2. Run the normal checks, update the README and refresh real application captures if the UI changed.
3. Push the version change to `main`. Release automation creates a matching `vMAJOR.MINOR.PATCH` tag and release.
4. Alternatively, push a matching version tag at the desired commit or manually run the Release workflow from `main` in the Actions tab. Existing releases are skipped; a mismatched tag fails validation.

For example, after preparing version 0.2.0:

```sh
git add Cargo.toml Cargo.lock README.md
git commit -m "Release v0.2.0"
git push origin main
```

If a run fails before publishing, rerun it from GitHub Actions. If a release already exists, inspect it before attempting any manual changes. Releases and artifacts remain subject to the repository visibility settings. No personal access token or signing secrets are required; the publishing job uses GitHub's built-in token. The packages are not externally signed or notarized.

The README retains the demo GIF and screenshots from the actual application. The release packaging process does not modify the terminal interface.
