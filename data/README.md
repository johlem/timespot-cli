# Location catalog

The bundled `locations.tsv` contains 5,047 distinct city/country/time-zone rows, derived from GeoNames' `cities15000.zip` and `countryInfo.txt`, retrieved December 31, 2026. It includes the 5,000 most populous source entries and additional national capitals. It is not a comprehensive gazetteer.

GeoNames data is licensed under [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). Attribution: [GeoNames](https://www.geonames.org/), [data exports](https://download.geonames.org/export/dump/). Changes: selected records, removed unneeded columns, mapped country codes to names and deduplicated. Data is supplied without warranty.

Regenerate from the original exports:

```sh
curl -LO https://download.geonames.org/export/dump/cities15000.zip
curl -LO https://download.geonames.org/export/dump/countryInfo.txt
python3 scripts/update_locations.py cities15000.zip countryInfo.txt
```

Time-zone calculations use the IANA data compiled into chrono-tz. Upgrade the dependency and rebuild to receive revised rules. There are no runtime network requests.
