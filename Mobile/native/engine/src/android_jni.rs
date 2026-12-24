#![cfg(target_os = "android")]

use jni::objects::{JClass, JFloatArray, JString};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;
use std::ffi::{CStr, CString};

fn jstr(env: &mut JNIEnv, value: &JString) -> String {
    env.get_string(value).map(|s| s.into()).unwrap_or_default()
}

fn cstring(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_else(|_| CString::new("").unwrap())
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeSetModelsDir(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
) {
    let path = cstring(&jstr(&mut env, &path));
    crate::transcriptico_set_models_dir(path.as_ptr());
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeSetPreferred(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) {
    let json = cstring(&jstr(&mut env, &json));
    crate::transcriptico_set_preferred(json.as_ptr());
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativePrepare(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::transcriptico_prepare();
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeStart(
    mut env: JNIEnv,
    _class: JClass,
    preferred: JString,
    auto_stop: jboolean,
    silence_seconds: jfloat,
    follow_focus: jboolean,
) {
    let preferred = cstring(&jstr(&mut env, &preferred));
    crate::transcriptico_start(
        preferred.as_ptr(),
        if auto_stop != 0 { 1 } else { 0 },
        silence_seconds,
        if follow_focus != 0 { 1 } else { 0 },
    );
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeAudio(
    env: JNIEnv,
    _class: JClass,
    pcm: JFloatArray,
    len: jint,
) {
    let len = len.max(0) as usize;
    let mut buf = vec![0f32; len];
    if env.get_float_array_region(&pcm, 0, &mut buf).is_ok() {
        crate::transcriptico_audio(buf.as_ptr(), buf.len());
    }
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeStop(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::transcriptico_stop();
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeCancel(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::transcriptico_cancel();
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeSetLanguage(
    mut env: JNIEnv,
    _class: JClass,
    code: JString,
) {
    let code = cstring(&jstr(&mut env, &code));
    crate::transcriptico_set_language(code.as_ptr());
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeDetectAny(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::transcriptico_detect_any();
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeNewFocus(
    _env: JNIEnv,
    _class: JClass,
) {
    crate::transcriptico_new_focus();
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeWaitEvent(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    let ptr = crate::transcriptico_wait_event();
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    let text = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap_or("{}");
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_transcriptico_EngineBridge_nativeTranscribeFile(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    language: JString,
) -> jstring {
    let path = jstr(&mut env, &path);
    let language = jstr(&mut env, &language);
    let text = crate::engine::transcribe_file(std::path::Path::new(&path), &language)
        .unwrap_or_else(|e| format!("error: {e}"));
    env.new_string(text)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
