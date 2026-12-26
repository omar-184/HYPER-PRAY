//! The app on Android: started by `hp-android`, and the bridge to
//! `MainActivity.java` for what only Java can ask of Android.
//!
//! This module uses `unsafe` in one place, [`with_activity`]: the Java VM
//! and the activity reach Rust only as raw pointers (from the
//! `android-activity` glue), which `jni` can wrap only in `unsafe`. The VM
//! lives as long as the process, and the activity's reference as long as the
//! `AndroidApp` it came from, which is held during each call.

use std::rc::Rc;

use hp_core::plan::Event;
use jni::objects::{JObject, JString, JValue};
use jni::{Env, JavaVM, jni_sig, jni_str};
use slint::ComponentHandle;
use slint::android::AndroidApp;

use crate::host::Host;

struct Phone(AndroidApp);

/// Runs the app until Android closes it.
pub fn main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("HyperPray"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("crashed: {info}")));
    if let Err(e) = slint::android::init(app.clone()) {
        log::error!("the screen did not start: {e}");
        return;
    }
    let phone = Phone(app);
    let Some(dir) = phone.text(jni_str!("folder")) else {
        log::error!("no folder to keep the settings in");
        return;
    };
    let shown = crate::open(dir.into(), Rc::new(phone)).and_then(|(ui, _screens)| {
        log::info!("the screens are open");
        ui.run()
    });
    if let Err(e) = shown {
        log::error!("the screens stopped: {e}");
    }
}

impl Phone {
    /// Runs `f` with the JNI environment and the activity.
    fn with_activity<T>(
        &self,
        f: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>,
    ) -> Option<T> {
        // SAFETY: android-activity gives the process's Java VM and the
        // activity's global reference; `self.0` keeps the second one alive.
        let vm = unsafe { JavaVM::from_raw(self.0.vm_as_ptr().cast()) };
        let done = vm.attach_current_thread(|env| -> jni::errors::Result<T> {
            // SAFETY: as above; the reference is global, so it is valid here,
            // and a `JObject` never frees it.
            let activity = unsafe { JObject::from_raw(env, self.0.activity_as_ptr().cast()) };
            f(env, &activity)
        });
        done.inspect_err(|e| log::warn!("Java: {e}")).ok()
    }

    /// Asks a method that answers with a string.
    fn text(&self, method: &'static jni::strings::JNIStr) -> Option<String> {
        self.with_activity(|env, activity| {
            let answer = env
                .call_method(activity, method, jni_sig!("()Ljava/lang/String;"), &[])?
                .l()?;
            let answer = env.cast_local::<JString>(answer)?;
            answer.try_to_string(env)
        })
    }

    fn call(&self, method: &'static jni::strings::JNIStr) {
        self.with_activity(|env, activity| {
            env.call_method(activity, method, jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn tell(&self, method: &'static jni::strings::JNIStr, text: &str) {
        self.with_activity(|env, activity| {
            let text = env.new_string(text)?;
            env.call_method(
                activity,
                method,
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&text)],
            )?;
            Ok(())
        });
    }
}

impl Host for Phone {
    fn is_phone(&self) -> bool {
        true
    }

    fn changed(&self) {
        self.call(jni_str!("changed"));
    }

    fn buzz(&self, pattern: &[i64]) {
        let pattern: Vec<String> = pattern.iter().map(ToString::to_string).collect();
        self.tell(jni_str!("buzz"), &pattern.join(","));
    }

    fn missing(&self) -> String {
        match self.text(jni_str!("missing")).as_deref() {
            Some("notices") => "اسمح بالإشعارات حتى يصلك الأذان. اضغط هنا",
            Some("alarms") => "اسمح بالمنبهات الدقيقة حتى لا يتأخر الأذان. اضغط هنا",
            Some("quiet") => "اسمح بالوصول إلى «عدم الإزعاج» حتى يعمل الصمت التلقائي. اضغط هنا",
            _ => "",
        }
        .to_owned()
    }

    fn allow(&self) {
        self.call(jni_str!("allow"));
    }

    fn choose_adhan(&self) {
        self.call(jni_str!("chooseAdhan"));
    }

    fn announce(&self, event: &Event) {
        self.tell(jni_str!("announce"), &event.title);
    }

    fn compass(&self, place: Option<(f64, f64)>) -> bool {
        let (lat, lng) = place.unwrap_or_default();
        self.with_activity(|env, activity| {
            env.call_method(
                activity,
                jni_str!("compass"),
                jni_sig!("(ZDD)Z"),
                &[
                    JValue::Bool(place.is_some()),
                    JValue::Double(lat),
                    JValue::Double(lng),
                ],
            )?
            .z()
        })
        .unwrap_or(false)
    }

    fn bars(&self, dark: bool) {
        self.with_activity(|env, activity| {
            env.call_method(
                activity,
                jni_str!("bars"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(dark)],
            )?;
            Ok(())
        });
    }

    fn update(&self) {
        self.call(jni_str!("update"));
    }

    fn leave(&self) {
        self.call(jni_str!("leave"));
    }
}
