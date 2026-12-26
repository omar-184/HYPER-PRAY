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

/// Countries by their two-letter codes.
const LANDS: &[(&str, &str)] = &[
    ("JO", "الأردن"),
    ("PS", "فلسطين"),
    ("SA", "المملكة العربية السعودية"),
    ("KW", "الكويت"),
    ("BH", "البحرين"),
    ("QA", "قطر"),
    ("AE", "الإمارات العربية المتحدة"),
    ("OM", "عُمان"),
    ("YE", "اليمن"),
    ("IQ", "العراق"),
    ("SY", "سوريا"),
    ("LB", "لبنان"),
    ("EG", "مصر"),
    ("SD", "السودان"),
    ("LY", "ليبيا"),
    ("TN", "تونس"),
    ("DZ", "الجزائر"),
    ("MA", "المغرب"),
    ("MR", "موريتانيا"),
    ("SO", "الصومال"),
    ("DJ", "جيبوتي"),
    ("TR", "تركيا"),
    ("IR", "إيران"),
    ("AF", "أفغانستان"),
    ("PK", "باكستان"),
    ("IN", "الهند"),
    ("BD", "بنغلاديش"),
    ("ID", "إندونيسيا"),
    ("MY", "ماليزيا"),
    ("SG", "سنغافورة"),
    ("UZ", "أوزبكستان"),
    ("AZ", "أذربيجان"),
    ("JP", "اليابان"),
    ("CN", "الصين"),
    ("GB", "المملكة المتحدة"),
    ("FR", "فرنسا"),
    ("DE", "ألمانيا"),
    ("NL", "هولندا"),
    ("BE", "بلجيكا"),
    ("AT", "النمسا"),
    ("CH", "سويسرا"),
    ("IT", "إيطاليا"),
    ("ES", "إسبانيا"),
    ("SE", "السويد"),
    ("NO", "النرويج"),
    ("DK", "الدانمرك"),
    ("RU", "روسيا"),
    ("BA", "البوسنة والهرسك"),
    ("US", "الولايات المتحدة"),
    ("CA", "كندا"),
    ("AU", "أستراليا"),
    ("ZA", "جنوب أفريقيا"),
    ("KE", "كينيا"),
    ("NG", "نيجيريا"),
    ("SN", "السنغال"),
    ("ET", "إثيوبيا"),
];

impl City {
    /// The country's name.
    pub fn land(&self) -> &str {
        let code = self.id.split('.').next().unwrap_or_default();
        LANDS.iter().find(|l| l.0 == code).map_or(code, |l| l.1)
    }
}

/// A name as it is compared: without vowel signs, the article and the ways
/// one letter can be written.
fn plain(text: &str) -> String {
    let letters: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !('\u{64b}'..='\u{65f}').contains(c))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ؤ' => 'و',
            'ئ' | 'ى' => 'ي',
            'ة' => 'ه',
            'a'..='z' | '\u{621}'..='\u{64a}' => c,
            _ => ' ',
        })
        .collect();
    letters
        .split_whitespace()
        .map(|w| w.strip_prefix("ال").filter(|w| !w.is_empty()).unwrap_or(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The cities one of whose names, or whose country, has a word that begins
/// like this. Every city when nothing is asked for.
pub fn search(text: &str) -> Vec<&'static City> {
    let want = format!(" {}", plain(text));
    let fits = |name: &str| format!(" {}", plain(name)).contains(&want);
    CITIES
        .iter()
        .filter(|c| fits(&c.name) || fits(&c.id[3..]) || fits(c.land()))
        .collect()
}
