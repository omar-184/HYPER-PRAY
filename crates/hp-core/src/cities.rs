//! The cities the app knows. The list is the adhkar app's own.

use std::sync::LazyLock;

use crate::times::Rule;

/// A place prayer times can be worked out for.
#[derive(Debug, Clone, PartialEq)]
pub struct City {
    /// Country code and English name, such as `JO.Amman`.
    pub id: String,
    /// The name shown.
    pub name: String,
    /// Time zone name.
    pub zone: String,
    /// The authority whose method is followed.
    pub rule: Rule,
    /// Degrees north.
    pub lat: f64,
    /// Degrees east.
    pub lng: f64,
    /// How much lower the horizon lies, in degrees, where the authority says.
    pub dip: Option<f64>,
    /// Minutes added to Fajr for the zone's eastern edge.
    pub early: f64,
}

/// The city shown until the person chooses theirs.
pub const DEFAULT: &str = "JO.Amman";

static CITIES: LazyLock<Vec<City>> = LazyLock::new(|| {
    include_str!("../data/cities.txt")
        .lines()
        .flat_map(line)
        .collect()
});

fn line(line: &str) -> Vec<City> {
    let mut parts = line.splitn(4, '|');
    let (Some(country), Some(zone), Some(rule), Some(places)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Vec::new();
    };
    let Some(rule) = Rule::named(rule) else {
        return Vec::new();
    };
    places
        .split(';')
        .filter_map(|place| {
            let f: Vec<&str> = place.split(',').collect();
            let number = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok());
            Some(City {
                id: format!("{country}.{}", f.get(1)?),
                name: (*f.first()?).to_owned(),
                zone: zone.to_owned(),
                rule,
                lat: number(2)?,
                lng: number(3)?,
                dip: number(4),
                early: number(5).unwrap_or(0.0),
            })
        })
        .collect()
}

/// Every city, by country.
pub fn all() -> &'static [City] {
    &CITIES
}

/// The city with this id, or the default when there is none.
pub fn find(id: &str) -> &'static City {
    CITIES
        .iter()
        .find(|c| c.id == id)
        .or_else(|| CITIES.iter().find(|c| c.id == DEFAULT))
        .unwrap_or(&CITIES[0])
}
