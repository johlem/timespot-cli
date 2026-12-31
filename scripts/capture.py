"""Capture the real compiled TUI through a PTY and xterm.js in Chromium.
Run on Linux: python3 scripts/capture.py --xterm /path/to/node_modules/@xterm/xterm
Requires playwright, Pillow, Chromium, and @xterm/xterm; no app-specific screen mock.
"""
import argparse
import datetime as dt
import fcntl
import os
import pathlib
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time
from zoneinfo import ZoneInfo
from PIL import Image
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument("--xterm", required=True, type=pathlib.Path)
parser.add_argument("--binary", default=pathlib.Path("target/debug/timespot"), type=pathlib.Path)
parser.add_argument("--output", default=pathlib.Path("docs/images"), type=pathlib.Path)
parser.add_argument("--chromium", default="/usr/bin/chromium")
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
binary = args.binary.resolve()
cols, rows = 105, 30
with tempfile.TemporaryDirectory(prefix="timespot-capture-", dir=os.getcwd()) as temp, sync_playwright() as pw:
    env = dict(os.environ, TIMESPOT_STATE=str(pathlib.Path(temp) / "state.json"), TERM="xterm-256color", COLORTERM="truecolor")
    env.pop("NO_COLOR", None)
    # Seed with real CLI commands and a fictional event at a future local time.
    subprocess.run([binary, "bookmark", "add", "London, United Kingdom"], env=env, check=True)
    subprocess.run([binary, "bookmark", "add", "Seoul"], env=env, check=True)
    future = (dt.datetime.now(ZoneInfo("Asia/Tokyo")) + dt.timedelta(hours=3)).strftime("%Y-%m-%d %H:%M")
    subprocess.run([binary, "event", "add", "Community livestream", "--location", "Tokyo", "--start", future], env=env, check=True)
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    proc = subprocess.Popen([binary, "--home", "Europe/Berlin"], stdin=slave, stdout=slave, stderr=slave, env=env, close_fds=True, start_new_session=True)
    os.close(slave)
    browser = pw.chromium.launch(executable_path=args.chromium, args=["--no-sandbox"])
    page = browser.new_page(viewport={"width": 1080, "height": 650}, device_scale_factor=1)
    page.set_content("""<html><body style="margin:0;background:#111720;padding:16px;box-sizing:border-box"><div id="term" style="display:inline-block"></div></body></html>""")
    page.add_style_tag(path=str(args.xterm.resolve()/"css/xterm.css"))
    page.add_script_tag(path=str(args.xterm.resolve()/"lib/xterm.js"))
    page.evaluate("""([cols,rows])=>{ window.t = new Terminal({cols,rows,fontFamily:'DejaVu Sans Mono',fontSize:15,lineHeight:1.13,scrollback:0,cursorBlink:false,theme:{background:'#111720',foreground:'#e7edf5',black:'#111720',brightBlack:'#586779',white:'#e7edf5'}}); t.open(document.getElementById('term')); }""", [cols, rows])
    frames = []
    def pump(seconds):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.05)[0]:
                buf = os.read(master, 65536)
                page.evaluate("bytes => new Promise(resolve => t.write(Uint8Array.from(bytes), resolve))", list(buf))
    def frame():
        page.wait_for_timeout(40)
        raw = page.locator("#term").screenshot()
        import io
        return Image.open(io.BytesIO(raw)).convert("RGB")
    def record(seconds):
        # Record at roughly 2 fps, preserving real clock updates.
        for _ in range(round(seconds * 2)):
            pump(0.42)
            frames.append(frame())
    def send(s):
        os.write(master, s)
    try:
        record(2)
        for key in b"Japan":
            send(bytes([key]))
            record(0.5)
        record(3)
        frame().save(args.output/"search.png", optimize=True)
        send(b"\r")
        record(3)
        frame().save(args.output/"bookmarks.png", optimize=True)
        send(b"\t\t\t")
        record(4)
        frame().save(args.output/"events.png", optimize=True)
        # 29 frames x 500 ms = 14.5 seconds.
        frames[0].save(args.output/"demo.gif", save_all=True, append_images=frames[1:], duration=500, loop=0, optimize=True)
        send(b"\x1b")
        proc.wait(timeout=5)
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait()
        os.close(master)
        browser.close()
for file in args.output.iterdir():
    if file.suffix in (".png", ".gif"):
        print(file, file.stat().st_size)
        assert file.stat().st_size < (3_000_000 if file.suffix==".gif" else 500_000)
