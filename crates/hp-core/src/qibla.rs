//! The direction of the Kaaba.

const KAABA: (f64, f64) = (21.422487, 39.826206);

/// Degrees clockwise from true north, along the shortest way there.
pub fn bearing(lat: f64, lng: f64) -> f64 {
    let (to, here) = (KAABA.0.to_radians(), lat.to_radians());
    let east = (KAABA.1 - lng).to_radians();
    let y = east.sin() * to.cos();
    let x = here.cos() * to.sin() - here.sin() * to.cos() * east.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}
