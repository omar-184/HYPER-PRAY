//! What the screens need from the system they run on.

use hp_core::plan::Event;

/// One system: Android, Windows, or a test.
pub trait Host {
    /// Now, in milliseconds since 1970.
    fn now(&self) -> i64 {
        jiff::Timestamp::now().as_millisecond()
    }
    /// A phone: it announces the times by itself, vibrates and has a compass.
    fn is_phone(&self) -> bool {
        false
    }
    /// The settings changed: the alarms are to be set again.
    fn changed(&self) {}
    /// Vibrates: on, off, on … in milliseconds.
    fn buzz(&self, _pattern: &[i64]) {}
    /// What the system still has to allow, in words. Empty when nothing.
    fn missing(&self) -> String {
        String::new()
    }
    /// Opens the place where that is allowed.
    fn allow(&self) {}
    /// Asks for a recording. The answer comes with [`crate::adhan_chosen`].
    fn choose_adhan(&self) {}
    /// Announces something that is due, or a test of the adhan.
    fn announce(&self, _event: &Event) {}
    /// Ends the sound.
    fn hush(&self) {}
    /// Starts the compass at a place, or stops it. False when there is none.
    /// The direction comes with [`crate::turned`].
    fn compass(&self, _place: Option<(f64, f64)>) -> bool {
        false
    }
    /// Whether the system's own signs at the top are drawn dark, for a light
    /// screen.
    fn bars(&self, _dark: bool) {}
    /// Looks for a new version now, and installs it. The answer comes with
    /// [`crate::update_told`].
    fn update(&self) {}
    /// Goes back to where the person came from.
    fn leave(&self) {}
}
