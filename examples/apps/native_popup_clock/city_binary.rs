// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use chrono_tz::Tz;

pub(super) struct Place<'a> {
    pub(super) name: &'a str,
    pub(super) country: &'a str,
    pub(super) region: &'a str,
    pub(super) zone: Tz,
}

type DecodeError = &'static str;

/// CITY v1 is little-endian: three table/block counts, length-prefixed UTF-8
/// dictionaries, then blocks of city names sharing a country/region and zone.
pub(super) fn decode(mut bytes: &[u8]) -> Result<Vec<Place<'_>>, DecodeError> {
    if take::<4>(&mut bytes)? != *b"CITY" || number(&mut bytes)? != 1 {
        return Err("unsupported GeoNames catalog header");
    }
    let region_count = number(&mut bytes)?;
    let zone_count = number(&mut bytes)?;
    let block_count = number(&mut bytes)?;
    let regions = (0..region_count)
        .map(|_| Ok((text(&mut bytes)?, text(&mut bytes)?)))
        .collect::<Result<Vec<_>, DecodeError>>()?;
    let zones = (0..zone_count)
        .map(|_| text(&mut bytes).map(str::parse::<Tz>))
        .collect::<Result<Vec<_>, _>>()?;
    let mut places = Vec::new();
    for _ in 0..block_count {
        let &(country, region) = regions
            .get(number(&mut bytes)?)
            .ok_or("invalid GeoNames region index")?;
        let zone = zones
            .get(number(&mut bytes)?)
            .ok_or("invalid GeoNames time zone index")?;
        for _ in 0..number(&mut bytes)? {
            let name = text(&mut bytes)?;
            // The city dump can be newer than the pinned time-zone rules.
            // Never assign a made-up offset to an unknown IANA identifier.
            if let Ok(zone) = zone {
                places.push(Place {
                    name,
                    country,
                    region,
                    zone: *zone,
                });
            }
        }
    }
    if !bytes.is_empty() {
        return Err("unexpected trailing GeoNames catalog data");
    }
    Ok(places)
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], DecodeError> {
    let (head, tail) = bytes
        .split_first_chunk()
        .ok_or("truncated GeoNames catalog")?;
    *bytes = tail;
    Ok(*head)
}

fn number(bytes: &mut &[u8]) -> Result<usize, DecodeError> {
    Ok(usize::from(u16::from_le_bytes(take(bytes)?)))
}

fn text<'a>(bytes: &mut &'a [u8]) -> Result<&'a str, DecodeError> {
    let [len] = take(bytes)?;
    let (head, tail) = bytes
        .split_at_checked(usize::from(len))
        .ok_or("truncated GeoNames text")?;
    *bytes = tail;
    std::str::from_utf8(head).map_err(|_| "invalid UTF-8 in GeoNames catalog")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_two_distinct_cities_sharing_the_same_dictionaries() {
        let fixture = b"CITY\x01\0\x01\0\x01\0\x01\0\x02BR\x02SP\x11America/Sao_Paulo\0\0\0\0\x02\0\x03Sao\x03Rio";
        let places = decode(fixture).unwrap();
        assert_eq!(
            places.iter().map(|p| p.name).collect::<Vec<_>>(),
            ["Sao", "Rio"]
        );
        assert_eq!(places[0].zone, places[1].zone);
        assert_eq!((places[0].country, places[0].region), ("BR", "SP"));
        for len in 0..fixture.len() {
            assert!(decode(&fixture[..len]).is_err(), "prefix length {len}");
        }
    }
}
