//! HYPER-PRAY on Android, as the library Java loads (`libhyperpray.so`):
//! it starts the screens, answers questions for the alarms and widgets, and
//! takes what Java has to tell the screens.
//!
//! `unsafe` is allowed for one thing: Android finds these functions by their
//! exact names, and Rust counts keeping a name (`no_mangle`) as unsafe.
#![allow(unsafe_code)]

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JString};

/// `Core.ask(String): String`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_hyperpray_Core_ask<'a>(
    mut env: EnvUnowned<'a>,
    _class: JClass<'a>,
    question: JString<'a>,
) -> JString<'a> {
    env.with_env(|env| -> jni::errors::Result<JString<'a>> {
        let question = question.try_to_string(env)?;
        // A panic must not cross into Java: it would end the app.
        let answer = std::panic::catch_unwind(|| hp_core::api::answer(&question))
            .unwrap_or_else(|_| r#"{"error":"the core stopped"}"#.to_owned());
        env.new_string(answer)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[cfg(target_os = "android")]
mod screens {
    use super::*;
    use jni::objects::JObject;
    use jni::sys::{jboolean, jfloat, jint};

    /// Started by the `android-activity` glue once the activity exists.
    #[unsafe(no_mangle)]
    fn android_main(app: slint::android::AndroidApp) {
        hp_app::android::main(app);
    }

    /// `MainActivity.onAdhan(String name)`: a recording was copied into the
    /// app's folder.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_hyperpray_MainActivity_onAdhan<'a>(
        mut env: EnvUnowned<'a>,
        _this: JObject<'a>,
        name: JString<'a>,
    ) {
        env.with_env(|env| -> jni::errors::Result<()> {
            hp_app::adhan_chosen(name.try_to_string(env)?);
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
    }

    /// `MainActivity.onTurn(float degrees, boolean sure)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_hyperpray_MainActivity_onTurn<'a>(
        _env: EnvUnowned<'a>,
        _this: JObject<'a>,
        degrees: jfloat,
        sure: jboolean,
    ) {
        hp_app::turned(degrees, sure);
    }

    /// `MainActivity.onUpdate(int how)`: how looking for a new version went.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_hyperpray_MainActivity_onUpdate<'a>(
        _env: EnvUnowned<'a>,
        _this: JObject<'a>,
        how: jint,
    ) {
        use hp_app::Update;
        hp_app::update_told(match how {
            0 => Update::Newest,
            1 => Update::Offline,
            2 => Update::Fetching,
            3 => Update::Waiting,
            4 => Update::Ask,
            _ => Update::Failed,
        });
    }

    /// `MainActivity.onFront(boolean front)`: opened again, or put aside.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_app_hyperpray_MainActivity_onFront<'a>(
        _env: EnvUnowned<'a>,
        _this: JObject<'a>,
        front: jboolean,
    ) {
        if front {
            hp_app::resumed();
        } else {
            hp_app::aside();
        }
    }
}
