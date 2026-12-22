use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::state::{FileEvent, FileRequestKind};

static FILE_EVENTS: OnceLock<Mutex<VecDeque<FileEvent>>> = OnceLock::new();

fn queue() -> &'static Mutex<VecDeque<FileEvent>> {
    FILE_EVENTS.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn push_file_event(ev: FileEvent) {
    if let Ok(mut q) = queue().lock() {
        q.push_back(ev);
    }
}

pub fn drain_file_events() -> Vec<FileEvent> {
    if let Ok(mut q) = queue().lock() {
        q.drain(..).collect()
    } else {
        Vec::new()
    }
}

/// Launches the Android SAF document open picker via `InochiActivity.openFilePicker`.
#[cfg(target_os = "android")]
pub fn request_open_file(kind: FileRequestKind, mime_type: &str) {
    use jni::objects::{JObject, JValue};

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) };
    let Ok(vm) = vm else {
        push_file_event(FileEvent::Error("Failed to get JavaVM".into()));
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        push_file_event(FileEvent::Error("Failed to attach JNI thread".into()));
        return;
    };
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let Ok(j_mime) = env.new_string(mime_type) else {
        return;
    };

    let res = env.call_method(
        &activity,
        "openFilePicker",
        "(ILjava/lang/String;)V",
        &[JValue::Int(kind as i32), JValue::Object(&j_mime)],
    );
    // Do not drop `activity` as a local ref we own—forget it since it's a global ref from ndk_context.
    std::mem::forget(activity);

    if let Err(e) = res {
        push_file_event(FileEvent::Error(format!("JNI openFilePicker error: {e}")));
    }
}

/// Launches the Android SAF document create picker via `InochiActivity.saveFilePicker`.
#[cfg(target_os = "android")]
pub fn request_save_file(suggested_name: &str, mime_type: &str, data: &[u8]) {
    use jni::objects::{JObject, JValue};

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) };
    let Ok(vm) = vm else {
        push_file_event(FileEvent::Error("Failed to get JavaVM".into()));
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        push_file_event(FileEvent::Error("Failed to attach JNI thread".into()));
        return;
    };
    let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
    let Ok(j_name) = env.new_string(suggested_name) else {
        return;
    };
    let Ok(j_mime) = env.new_string(mime_type) else {
        return;
    };
    let Ok(j_bytes) = env.byte_array_from_slice(data) else {
        return;
    };

    let res = env.call_method(
        &activity,
        "saveFilePicker",
        "(Ljava/lang/String;Ljava/lang/String;[B)V",
        &[
            JValue::Object(&j_name),
            JValue::Object(&j_mime),
            JValue::Object(&j_bytes),
        ],
    );
    std::mem::forget(activity);

    if let Err(e) = res {
        push_file_event(FileEvent::Error(format!("JNI saveFilePicker error: {e}")));
    }
}

#[cfg(not(target_os = "android"))]
pub fn request_open_file(_kind: FileRequestKind, _mime_type: &str) {
    push_file_event(FileEvent::Error(
        "File picker is only available on Android".into(),
    ));
}

#[cfg(not(target_os = "android"))]
pub fn request_save_file(_suggested_name: &str, _mime_type: &str, _data: &[u8]) {
    push_file_event(FileEvent::Error(
        "File saver is only available on Android".into(),
    ));
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_inochi_creator_InochiActivity_nativeOnFileOpened(
    mut env: jni::objects::JNIEnv,
    _this: jni::objects::JObject,
    request_code: jni::sys::jint,
    name: jni::objects::JString,
    data: jni::objects::JByteArray,
) {
    let Some(kind) = FileRequestKind::from_i32(request_code) else {
        return;
    };
    let file_name: String = env
        .get_string(&name)
        .map(|s| s.into())
        .unwrap_or_else(|_| "unknown".to_string());
    let Ok(bytes) = env.convert_byte_array(data) else {
        push_file_event(FileEvent::Error("Failed to read picked file bytes".into()));
        return;
    };
    push_file_event(FileEvent::Opened {
        kind,
        name: file_name,
        bytes,
    });
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_inochi_creator_InochiActivity_nativeOnFileSaved(
    mut env: jni::objects::JNIEnv,
    _this: jni::objects::JObject,
    ok: jni::sys::jboolean,
    message: jni::objects::JString,
) {
    let msg: String = env
        .get_string(&message)
        .map(|s| s.into())
        .unwrap_or_default();
    push_file_event(FileEvent::Saved {
        ok: ok != 0,
        message: msg,
    });
}
