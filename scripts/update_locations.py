"""Generate the bundled offline catalog from GeoNames dumps (CC BY 4.0)."""
import argparse
import pathlib
import zipfile

p = argparse.ArgumentParser()
p.add_argument("cities_zip", type=pathlib.Path)
p.add_argument("country_info", type=pathlib.Path)
p.add_argument("--output", type=pathlib.Path, default=pathlib.Path("data/locations.tsv"))
args = p.parse_args()
countries = {}
for line in args.country_info.read_text(encoding="utf-8").splitlines():
    if line and not line.startswith("#"):
        f = line.split("\t")
        countries[f[0]] = f[4]
with zipfile.ZipFile(args.cities_zip) as z:
    rows = [line.split("\t") for line in z.read("cities15000.txt").decode("utf-8").splitlines()]
# Keep every national capital and the 5,000 most populous entries.
rows.sort(key=lambda f: (-int(f[14]), f[0]))
selected = rows[:5000] + [f for f in rows[5000:] if f[7] == "PPLC"]
seen = set()
with args.output.open("w", encoding="utf-8", newline="\n") as out:
    for f in selected:
        item = (f[1], countries.get(f[8], f[8]), f[17])
        if item not in seen and all(item):
            seen.add(item)
            out.write("\t".join(item) + "\n")
print(f"Wrote {len(seen)} locations to {args.output}")
