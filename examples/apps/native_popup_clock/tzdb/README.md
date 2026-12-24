# IANA city and country data

`zone.tab` and `iso3166.tab` are unmodified public-domain tables from
[IANA tzdata 2025b](https://data.iana.org/time-zones/releases/tzdata2025b.tar.gz),
matching the timezone rules in the project's `chrono-tz` 0.10.4 dependency.
Use `zone.tab` here because it gives a representative locality per country
even when multiple countries share a timezone rule. This is a global
timezone-location catalog, not a gazetteer of every city. Refresh both tables
together when updating the bundled timezone rules. The example embeds them,
so browsing and search work offline on systems without a local tzdata install.

## Experimental GeoNames catalog

[`cities15000.bin`](cities15000.bin) is an uncompressed derivative of the
[GeoNames `cities15000` dump](https://download.geonames.org/export/dump/cities15000.zip)
of 2026-12-24, provided by [GeoNames](https://www.geonames.org/) under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The source archive's
SHA-256 is `3f9e986b9cd9512d33b33f5a7b33c2503fa9f6ea6154e57543f7cf251e594476`.

To reproduce the asset from that archive:

```sh
python3 build_geonames.py /path/to/cities15000.zip cities15000.bin
```

The importer keeps UTF-8 city names, country and admin1 region codes, and IANA
timezone identifiers. It removes duplicates of that projection (including
case-equivalent spellings). The 34,180 retained rows occupy 395,618 bytes:
each group of city names references shared country/region and timezone
dictionaries. `city_binary.rs` reads the versioned little-endian format
directly from embedded bytes; there is no decompressor or runtime download.

The demo retains the IANA fallback entries and merges matching representative
cities instead of showing them twice. Distinct locales in the same timezone
remain separate, and homonyms include a region code (a state abbreviation in
Brazil). Unknown timezone identifiers are left out rather than given an
incorrect offset. The demo's search results are capped at 48 per query;
refine the text to find other entries.
