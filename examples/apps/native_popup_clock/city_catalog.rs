// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use chrono_tz::Tz;

use super::city_binary::{Place, decode};

const COUNTRIES: &str = include_str!("tzdb/iso3166.tab");
const ZONES: &str = include_str!("tzdb/zone.tab");
const GEONAMES: &[u8] = include_bytes!("tzdb/cities15000.bin");
const MAX_RESULTS: usize = 48;

pub(super) struct City {
    pub(super) name: String,
    pub(super) remove_label: String,
    pub(super) zone: Tz,
    search_key: String,
}

pub(super) fn cities() -> &'static [City] {
    static CITIES: OnceLock<Vec<City>> = OnceLock::new();
    CITIES.get_or_init(|| {
        let countries: HashMap<_, _> = table_rows(COUNTRIES)
            .filter_map(|line| line.split_once('\t'))
            .collect();
        let mut geonames = decode(GEONAMES).expect("invalid bundled GeoNames city catalog");
        for place in &mut geonames {
            correct_representative_zone(place);
        }
        let normalized: Vec<_> = geonames.iter().map(|place| fold(place.name)).collect();
        let (overlaps, name_counts, region_counts) = geo_counts(&geonames, &normalized);
        let mut aliases = HashSet::new();
        let mut cities: Vec<_> = table_rows(ZONES)
            .filter_map(|line| iana_city(line, &countries, &overlaps, &mut aliases))
            .collect();
        cities.sort_by(|left, right| left.name.cmp(&right.name));
        let iana_labels: HashSet<_> = cities.iter().map(|city| city.name.as_str()).collect();
        let additions: Vec<_> = geonames
            .iter()
            .zip(normalized.iter())
            .filter_map(|(place, name)| {
                let key = (name.as_str(), place.country);
                if aliases.contains(&(name.clone(), place.country, place.zone)) {
                    return None;
                }
                let country = country_name(&countries, place.country);
                let mut display = format!("{}, {country}", place.name);
                if name_counts[&key] > 1 || iana_labels.contains(display.as_str()) {
                    if !place.region.is_empty() {
                        display
                            .push_str(&format!(" · {}", region_label(place.country, place.region)));
                    }
                    if region_counts[&(key, place.region)] > 1 || place.region.is_empty() {
                        display.push_str(&format!(" · {}", place.zone));
                    }
                }
                Some(city(display, place.country, place.zone))
            })
            .collect();
        cities.extend(additions);
        cities
    })
}

#[cfg(test)]
pub(super) fn city_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| cities().iter().map(|city| city.name.as_str()).collect())
}

pub(super) fn default_city() -> usize {
    cities()
        .iter()
        .position(|city| city.name == "São Paulo, Brasil")
        .expect("IANA catalog must include São Paulo")
}

fn table_rows(table: &str) -> impl Iterator<Item = &str> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

type PlaceKey<'a> = (&'a str, &'a str);
type ZoneKey<'a> = (&'a str, &'a str, Tz);
type GeoCounts<'a> = (
    HashMap<ZoneKey<'a>, usize>,
    HashMap<PlaceKey<'a>, usize>,
    HashMap<(PlaceKey<'a>, &'a str), usize>,
);

fn geo_counts<'a>(places: &'a [Place<'a>], names: &'a [String]) -> GeoCounts<'a> {
    let mut overlaps = HashMap::new();
    let mut names_count = HashMap::new();
    let mut region_counts = HashMap::new();
    for (place, name) in places.iter().zip(names) {
        let key = (name.as_str(), place.country);
        *overlaps.entry((key.0, key.1, place.zone)).or_default() += 1;
        *names_count.entry(key).or_default() += 1;
        *region_counts.entry((key, place.region)).or_default() += 1;
    }
    (overlaps, names_count, region_counts)
}

fn iana_city(
    line: &'static str,
    countries: &HashMap<&str, &str>,
    overlaps: &HashMap<ZoneKey<'_>, usize>,
    aliases: &mut HashSet<(String, &'static str, Tz)>,
) -> Option<City> {
    let mut columns = line.split('\t');
    let code = columns.next().expect("zone.tab country code");
    let name = columns.nth(1).expect("zone.tab timezone identifier");
    let zone = name
        .parse()
        .expect("zone.tab and chrono-tz must use the same IANA release");
    let representative = name.rsplit('/').next().unwrap_or(name);
    let canonical = fold(representative);
    let localized = localized_name(name);
    let alternative = localized.map(|label| label.split(',').next().unwrap_or(label));
    let official_alias = (name == "America/Matamoros").then_some("Heroica Matamoros");
    let alternatives = std::iter::once(canonical)
        .chain(alternative.into_iter().chain(official_alias).map(fold))
        .collect::<Vec<_>>();
    // If more than one GeoNames region matches this representative spelling,
    // the regionless IANA row would be a third indistinguishable result.
    if alternatives.iter().any(|name| {
        overlaps
            .get(&(name.as_str(), code, zone))
            .is_some_and(|&n| n > 1)
    }) && name != "America/Sao_Paulo"
    {
        return None;
    }
    for alias in alternatives {
        if overlaps.get(&(alias.as_str(), code, zone)) == Some(&1) {
            aliases.insert((alias, code, zone));
        }
    }
    let name = localized.map_or_else(
        || {
            format!(
                "{}, {}",
                representative.replace('_', " "),
                country_name(countries, code)
            )
        },
        str::to_owned,
    );
    let mut city = city(name, code, zone);
    if let Some(alias) = official_alias {
        city.search_key.push(' ');
        city.search_key.push_str(&fold(alias));
    }
    Some(city)
}

fn correct_representative_zone(place: &mut Place<'_>) {
    // For these two representative cities the pinned IANA table has its own
    // zone, while the GeoNames snapshot assigns the broader regional zone.
    // Country AND admin1 must match; same-named cities elsewhere stay intact.
    match (place.name, place.country, place.region) {
        ("Ceuta", "ES", "CE") => place.zone = chrono_tz::Africa::Ceuta,
        ("Vincennes", "US", "IN") => place.zone = chrono_tz::America::Indiana::Vincennes,
        _ => {}
    }
}

fn country_name<'a>(countries: &HashMap<&str, &'a str>, code: &'a str) -> &'a str {
    if code == "BR" {
        "Brasil"
    } else {
        countries.get(code).copied().unwrap_or(code)
    }
}

fn region_label<'a>(country: &str, region: &'a str) -> &'a str {
    const BRAZIL: [&str; 32] = [
        "", "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "", "", "MS", "", "MA", "MT", "MG",
        "PA", "PB", "PR", "", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "GO", "PE",
        "TO",
    ];
    if country != "BR" {
        return region;
    }
    region
        .parse::<usize>()
        .ok()
        .and_then(|index| BRAZIL.get(index).copied())
        .filter(|code| !code.is_empty())
        .unwrap_or(region)
}

fn city(name: String, code: &str, zone: Tz) -> City {
    let remove_label = format!("Remover {name}");
    let country_alias = if code == "BR" { " brazil" } else { "" };
    let search_key = fold(&format!("{name} {code}{country_alias}"));
    City {
        name,
        remove_label,
        zone,
        search_key,
    }
}

/// Materialize a bounded list only when the draft changes. The ComboBox then
/// reuses these results for paint, input and accessibility instead of rescanning
/// the entire GeoNames catalog on each of those paths.
pub(super) fn search(query: &str) -> Vec<usize> {
    let query = fold(query);
    let query = query.trim();
    if query.is_empty() {
        return (0..cities().len().min(MAX_RESULTS)).collect();
    }
    let mut prefixes = Vec::new();
    let mut matches = Vec::new();
    for (index, city) in cities().iter().enumerate() {
        if city.search_key.starts_with(query) {
            prefixes.push(index);
            if prefixes.len() == MAX_RESULTS {
                break;
            }
        } else if matches.len() < MAX_RESULTS && city.search_key.contains(query) {
            matches.push(index);
        }
    }
    prefixes.extend(matches.into_iter().take(MAX_RESULTS - prefixes.len()));
    prefixes
}

fn fold(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            '_' => ' ',
            other => other,
        })
        .collect()
}

// Keep the localized labels from the original example. The rest come from
// IANA's representative locality and English country names, not a translation service.
fn localized_name(zone: &str) -> Option<&'static str> {
    Some(match zone {
        "America/Sao_Paulo" => "São Paulo, Brasil",
        "Europe/Lisbon" => "Lisboa, Portugal",
        "America/New_York" => "Nova York, EUA",
        "America/Santiago" => "Santiago, Chile",
        "Africa/Cairo" => "Cairo, Egito",
        "Europe/Paris" => "Paris, França",
        "Africa/Nairobi" => "Nairóbi, Quênia",
        "Asia/Kathmandu" => "Katmandu, Nepal",
        "Asia/Tokyo" => "Tóquio, Japão",
        "Australia/Sydney" => "Sydney, Austrália",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_global_coverage_and_searches_city_or_country() {
        let names = city_names();
        assert!(names.len() > 34_000);
        let mut seen = HashMap::new();
        let duplicates: Vec<_> = cities()
            .iter()
            .filter_map(|city| {
                seen.insert(&city.name, city.zone)
                    .map(|previous| (&city.name, previous, city.zone))
            })
            .collect();
        assert!(
            duplicates.is_empty(),
            "repeated option labels: {duplicates:?}"
        );
        assert!(
            table_rows(ZONES)
                .filter_map(|row| row.split('\t').next())
                .collect::<std::collections::HashSet<_>>()
                .len()
                > 200
        );
        for (query, expected) in [
            ("sao paulo", "São Paulo, Brasil"),
            ("nepal", "Katmandu, Nepal"),
            ("iceland", "Reykjavik, Iceland"),
        ] {
            assert!(
                search(query).iter().any(|&index| names[index] == expected),
                "{query}"
            );
        }
    }

    #[test]
    fn geonames_adds_cities_without_merging_shared_timezones_or_duplicating_iana() {
        let catalog = cities();
        let matches: Vec<_> = search("sao paulo")
            .into_iter()
            .filter(|&index| catalog[index].name == "São Paulo, Brasil")
            .collect();
        assert_eq!(matches, [default_city()]);
        for name in ["Rio de Janeiro, Brasil", "Brasília, Brasil"] {
            let matches: Vec<_> = catalog.iter().filter(|city| city.name == name).collect();
            assert_eq!(matches.len(), 1, "{name}");
            assert_eq!(matches[0].zone, catalog[default_city()].zone);
        }
        assert_eq!(search("brasil").len(), MAX_RESULTS);
        assert!(search("zzz-unknown-city").is_empty());
        for label in ["Rio Claro, Brasil · RJ", "Rio Claro, Brasil · SP"] {
            assert!(
                search("rio claro")
                    .iter()
                    .any(|&i| catalog[i].name == label),
                "{label}"
            );
        }
        for (query, expected, zone) in [
            ("ceuta", "Ceuta, Spain", chrono_tz::Africa::Ceuta),
            (
                "heroica matamoros",
                "Matamoros, Mexico",
                chrono_tz::America::Matamoros,
            ),
            (
                "vincennes",
                "Vincennes, United States",
                chrono_tz::America::Indiana::Vincennes,
            ),
        ] {
            let hits = search(query);
            assert!(
                hits.iter()
                    .any(|&i| catalog[i].name == expected && catalog[i].zone == zone)
            );
        }
        assert!(
            search("petersburg")
                .iter()
                .any(|&i| catalog[i].name == "Petersburg, United States · VA")
        );
    }
}
