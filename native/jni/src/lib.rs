//! The core for Kotlin (app.turbopantry.Rust): JSON in, JSON out. A panic never crosses into Java.
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use pantry_core::Core;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{LazyLock, Mutex};

static CORE: LazyLock<Mutex<Core>> = LazyLock::new(Default::default);

#[no_mangle]
pub extern "system" fn Java_app_turbopantry_Rust_core(mut env: JNIEnv, _: JClass, name: JString, args: JString) -> jstring {
    let mut text = |s: &JString| -> String { if s.is_null() { String::new() } else { env.get_string(s).map(Into::into).unwrap_or_default() } };
    let (n, a) = (text(&name), text(&args));
    let out = catch_unwind(AssertUnwindSafe(|| CORE.lock().unwrap_or_else(|e| e.into_inner()).call(&n, &a))).unwrap_or_else(|_| format!("{{\"error\":\"the core stopped at {n}\"}}"));
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
