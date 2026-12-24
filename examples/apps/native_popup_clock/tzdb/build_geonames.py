"""Pack a local GeoNames cities15000.zip into the demo's raw CITY v1 format."""

import argparse
from itertools import groupby
from pathlib import Path
from struct import pack
import unicodedata
from zipfile import ZipFile


def identity(row):
    name, country, region, zone = row
    normalized = unicodedata.normalize("NFC", name).casefold()
    return normalized, country, region, zone


def source_rows(archive):
    with ZipFile(archive) as source:
        lines = source.read("cities15000.txt").decode("utf-8").splitlines()
    rows = set()
    for line in lines:
        fields = line.split("\t")
        if len(fields) != 19 or not all(fields[i] for i in (1, 8, 17)):
            raise ValueError("expected GeoNames city, country, and IANA timezone")
        rows.add(tuple(fields[i] for i in (1, 8, 10, 17)))
    # Keep differently accented names when they describe different places.
    unique = {identity(row): row for row in sorted(rows, reverse=True)}
    return len(lines), sorted(unique.values(), key=lambda row: (row[1:], row[0]))


def text(value):
    encoded = value.encode("utf-8")
    return pack("<B", len(encoded)) + encoded


def catalog(rows):
    regions = sorted({(row[1], row[2]) for row in rows})
    zones = sorted({row[3] for row in rows})
    region_ids = {region: index for index, region in enumerate(regions)}
    zone_ids = {zone: index for index, zone in enumerate(zones)}
    blocks = [(key, list(group)) for key, group in groupby(rows, lambda row: row[1:])]
    yield pack("<4sHHHH", b"CITY", 1, len(regions), len(zones), len(blocks))
    for country, region in regions:
        yield text(country) + text(region)
    for zone in zones:
        yield text(zone)
    for (country, region, zone), cities in blocks:
        yield pack("<HHH", region_ids[country, region], zone_ids[zone], len(cities))
        for city, *_ in cities:
            yield text(city)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    count, rows = source_rows(args.archive)
    payload = b"".join(catalog(rows))
    args.output.write_bytes(payload)
    print(f"{len(rows)} of {count} rows; {len(payload)} bytes")


if __name__ == "__main__":
    main()
