//! The door between Android's Java and the core: one function that takes a
//! question in JSON and gives back the answer.
//!
//! `unsafe` is allowed for one thing: Java finds the function by its exact
//! name, and Rust counts keeping a name (`no_mangle`) as unsafe.
#![allow(unsafe_code)]

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;

/// `Core.ask(String): String`. Null only when Java itself is out of memory.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_hyperpray_Core_ask<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    question: JString<'a>,
) -> jstring {
    let question: String = env
        .get_string(&question)
        .map(Into::into)
        .unwrap_or_default();
    // A panic must not cross into Java: it would end the app.
    let answer = std::panic::catch_unwind(|| hp_core::api::answer(&question))
        .unwrap_or_else(|_| r#"{"error":"the core stopped"}"#.to_owned());
    env.new_string(answer)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}
