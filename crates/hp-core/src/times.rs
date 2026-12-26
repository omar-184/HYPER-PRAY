//! Prayer times, worked out from the sun at each time's own moment. The same
//! method as the adhkar app, so that the two always agree.

use jiff::civil::Date;

use crate::cities::City;
use crate::hijri;

const MINUTE: f64 = 60_000.0;

/// One of the day's times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Time {
    /// Dawn.
    Fajr,
    /// Not a prayer: Fajr ends here.
    Sunrise,
    /// Noon; the Friday prayer on Fridays.
    Dhuhr,
    /// Afternoon.
    Asr,
    /// Sunset.
    Maghrib,
    /// Night.
    Isha,
}

impl Time {
    /// All six, in the day's order.
    pub const ALL: [Time; 6] = [
        Time::Fajr,
        Time::Sunrise,
        Time::Dhuhr,
        Time::Asr,
        Time::Maghrib,
        Time::Isha,
    ];
    /// The five prayers.
    pub const PRAYERS: [Time; 5] = [
        Time::Fajr,
        Time::Dhuhr,
        Time::Asr,
        Time::Maghrib,
        Time::Isha,
    ];

    /// Its place among the five prayers.
    pub fn prayer(self) -> Option<usize> {
        Time::PRAYERS.iter().position(|p| *p == self)
    }
}

/// An authority's method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    key: &'static str,
    /// The authority, as shown.
    pub by: &'static str,
    fajr: f64,
    isha: f64,
    /// Minutes from Maghrib to Isha, where there is no angle.
    isha_after: Option<f64>,
    noon_add: f64,
    asr_add: f64,
    maghrib_add: f64,
    ends_add: f64,
    dip: f64,
    /// Maghrib by an angle instead of sunset.
    low: Option<f64>,
    shadow: f64,
    /// Count the bending of light at Asr.
    air: bool,
    up: bool,
}

const PLAIN: Rule = Rule {
    key: "wl",
    by: "رابطة العالم الإسلامي",
    fajr: 18.0,
    isha: 17.0,
    isha_after: None,
    noon_add: 0.0,
    asr_add: 0.0,
    maghrib_add: 0.0,
    ends_add: 0.0,
    dip: 0.0,
    low: None,
    shadow: 1.0,
    air: false,
    up: false,
};

#[rustfmt::skip]
const RULES: [Rule; 16] = [
    Rule { key: "jo", by: "وزارة الأوقاف الأردنية", isha: 18.0, air: true, ..PLAIN },
    Rule { key: "sa", by: "تقويم أم القرى", fajr: 18.5, isha_after: Some(90.0), up: true, ..PLAIN },
    Rule { key: "eg", by: "الهيئة المصرية العامة للمساحة", fajr: 19.5, isha: 17.5, ..PLAIN },
    Rule { key: "kw", by: "وزارة الأوقاف الكويتية", isha: 17.5, ..PLAIN },
    Rule { key: "qa", by: "دار التقويم القطري", isha_after: Some(90.0), noon_add: 1.0, asr_add: 1.0, maghrib_add: 2.0, ..PLAIN },
    Rule { key: "ae", by: "الهيئة العامة للشؤون الإسلامية في الإمارات", isha: 18.0, noon_add: 2.0, dip: 0.54, air: true, ..PLAIN },
    Rule { key: "om", by: "وزارة الأوقاف العُمانية", isha: 18.0, noon_add: 5.0, asr_add: 5.0, maghrib_add: 5.0, ..PLAIN },
    Rule { key: "dz", by: "وزارة الشؤون الدينية الجزائرية", maghrib_add: 3.0, up: true, ..PLAIN },
    Rule { key: "tn", by: "المعهد الوطني للرصد الجوي في تونس", isha: 18.0, noon_add: 7.0, maghrib_add: 2.0, ..PLAIN },
    Rule { key: "ma", by: "وزارة الأوقاف المغربية", fajr: 19.0, noon_add: 5.0, maghrib_add: 1.8, dip: 0.5, air: true, ..PLAIN },
    Rule { key: "tr", by: "رئاسة الشؤون الدينية التركية", noon_add: 5.0, asr_add: 4.0, maghrib_add: 7.0, ..PLAIN },
    Rule { key: "ir", by: "معهد الجيوفيزياء بجامعة طهران", fajr: 17.7, isha: 14.0, low: Some(4.5), ..PLAIN },
    Rule { key: "pk", by: "جامعة العلوم الإسلامية بكراتشي", isha: 18.0, shadow: 2.0, ..PLAIN },
    Rule { key: "id", by: "وزارة الشؤون الدينية الإندونيسية", fajr: 20.0, isha: 18.0, noon_add: 3.0, asr_add: 2.0, maghrib_add: 2.0, ends_add: 2.0, dip: 0.17, ..PLAIN },
    Rule { key: "na", by: "الجمعية الإسلامية لأمريكا الشمالية", fajr: 15.0, isha: 15.0, ..PLAIN },
    PLAIN,
];

impl Rule {
    /// The rule the city list calls by this short name.
    pub fn named(key: &str) -> Option<Rule> {
        RULES.iter().find(|r| r.key == key).copied()
    }
}

fn sin(x: f64) -> f64 {
    x.to_radians().sin()
}
fn cos(x: f64) -> f64 {
    x.to_radians().cos()
}
fn tan(x: f64) -> f64 {
    x.to_radians().tan()
}

/// The sun's declination in degrees, and the UTC minute it stands over
/// Greenwich.
fn sun(ms: f64) -> (f64, f64) {
    let t = (ms / 864e5 - 10957.5) / 36525.0;
    let mean = 280.46646 + 36000.76983 * t;
    let anomaly = 357.52911 + 35999.05029 * t;
    let node = 125.04 - 1934.136 * t;
    let l = mean
        + (1.914602 - 0.004817 * t) * sin(anomaly)
        + 0.019993 * sin(2.0 * anomaly)
        + 0.000289 * sin(3.0 * anomaly)
        - 0.00569
        - 0.00478 * sin(node);
    let e = 23.439291 - 0.0130042 * t + 0.00256 * cos(node);
    let q = mean
        - 0.0057183
        - 0.00478 * sin(node) * cos(e)
        - (cos(e) * sin(l)).atan2(cos(l)).to_degrees();
    let turns = (q / 360.0 + 0.5).floor();
    (
        (sin(e) * sin(l)).asin().to_degrees(),
        720.0 - 4.0 * (q - 360.0 * turns),
    )
}

/// The six times of a city's civil day, as milliseconds since 1970, in
/// [`Time::ALL`]'s order. `adjust` moves each prayer by some minutes.
pub fn of_day(city: &City, day: Date, adjust: &[i32; 5]) -> [i64; 6] {
    let k = &city.rule;
    let zero = days_since_1970(day) as f64 * 864e5;
    let at = |t: f64| {
        let (dec, over) = sun(zero + t * MINUTE);
        (dec, over - 4.0 * city.lng)
    };
    let mut noon = 720.0 - 4.0 * city.lng;
    for _ in 0..3 {
        noon = at(noon).1;
    }
    let when = |altitude: f64, side: f64, mut t: f64| {
        for _ in 0..4 {
            let (dec, n) = at(t);
            let v = (sin(altitude) - sin(city.lat) * sin(dec)) / (cos(city.lat) * cos(dec));
            if v.abs() > 1.0 {
                return f64::NAN;
            }
            t = n + side * 4.0 * v.acos().to_degrees();
        }
        t
    };
    let dip = city.dip.unwrap_or(k.dip);
    let rise = when(-0.8333, -1.0, noon - 360.0);
    let set = when(-0.8333 - dip, 1.0, noon + 360.0);

    let high = 90.0 - (city.lat - at(noon).0).abs();
    let bent = if k.air {
        1.02 / 60.0 / tan(high + 10.3 / (high + 5.11))
    } else {
        0.0
    };
    let low = (1.0 / (k.shadow + 1.0 / tan(high + bent)))
        .atan()
        .to_degrees();
    let bent = if k.air {
        1.0 / 60.0 / tan(low + 7.31 / (low + 4.4))
    } else {
        0.0
    };
    let asr = when(low - bent, 1.0, noon + 200.0);

    // Far north the summer sun never gets that low: a seventh of the night
    // stands in. `!(a > b)` also covers a time that does not exist (NaN).
    let share = (1440.0 - (set - rise)) / if city.lat.abs() > 48.0 { 7.0 } else { 2.0 };
    let mut fajr = when(-k.fajr, -1.0, noon - 420.0);
    if fajr.is_nan() || fajr <= rise - share {
        fajr = rise - share;
    }
    let mut maghrib = k.low.map_or(set, |angle| when(-angle, 1.0, noon + 380.0));
    let mut isha = 0.0;
    if k.isha_after.is_none() {
        isha = when(-k.isha, 1.0, noon + 420.0);
        if isha.is_nan() || isha >= set + share {
            isha = set + share;
        }
    }
    fajr += city.early + k.ends_add - if k.key == "qa" { 1.0 } else { 0.0 };
    maghrib += k.maghrib_add;
    isha += k.ends_add;

    let whole = |t: f64| {
        if k.up {
            (t + 1.0 / 60.0).ceil()
        } else {
            (t + 0.5).floor()
        }
    };
    if let Some(after) = k.isha_after {
        let after = if k.key == "sa" && hijri::of(day, 0).month == 9 {
            120.0
        } else {
            after
        };
        isha = whole(maghrib) + after;
    }
    // Sunrise ends Fajr: seen from a height it comes earlier, as sunset
    // comes later.
    let sunrise = when(-0.8333 - dip, -1.0, noon - 360.0);
    let [a, b, c, d, e] = adjust.map(f64::from);
    [
        whole(fajr) + a,
        whole(sunrise),
        whole(noon + k.noon_add) + b,
        whole(asr + k.asr_add) + c,
        whole(maghrib) + d,
        whole(isha) + e,
    ]
    .map(|t| (zero + t * MINUTE) as i64)
}

fn days_since_1970(day: Date) -> i64 {
    let first = jiff::civil::date(1970, 1, 1);
    day.since(first)
        .map_or(0, |span| i64::from(span.get_days()))
}
