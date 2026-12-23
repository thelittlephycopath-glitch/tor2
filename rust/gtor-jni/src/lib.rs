//! JNI bridge exposing pure `gtor-core` functions to the Android app.
//!
//! The Kotlin wrapper (`NativeBridge`) treats any load or call failure as "native unavailable"
//! and falls back to the Kotlin implementation, so the app never depends on this library being
//! present or correct. Every entry point validates inputs, catches panics, and returns null
//! instead of unwinding across the FFI boundary.

use jni::objects::{JByteArray, JObject, JObjectArray, JString};
use jni::sys::{jbyteArray, jobjectArray, jstring};
use jni::JNIEnv;

/// Rotates the first manual bridge line to the end, preserving every line.
///
/// Returns null for a null array, any JNI error, or any panic; the caller then uses the Kotlin
/// implementation.
#[no_mangle]
pub extern "system" fn Java_org_torproject_vpn_security_GtorNative_nativeRotateBridgeLines(
    mut env: JNIEnv,
    _class: JObject,
    lines: JObjectArray,
) -> jobjectArray {
    let outcome =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rotate(&mut env, &lines)));
    match outcome {
        Ok(Ok(array)) => array,
        _ => std::ptr::null_mut(),
    }
}

fn rotate(env: &mut JNIEnv, lines: &JObjectArray) -> jni::errors::Result<jobjectArray> {
    if lines.is_null() {
        return Ok(std::ptr::null_mut());
    }
    let length = env.get_array_length(lines)?;
    let mut input = Vec::with_capacity(length.max(0) as usize);
    for index in 0..length {
        let element = env.get_object_array_element(lines, index)?;
        let jstring = JString::from(element);
        let text = env.get_string(&jstring)?;
        input.push(String::from(text));
    }

    let rotated = gtor_core::recovery::rotate_bridge_lines(&input);
    let string_class = env.find_class("java/lang/String")?;
    let output = env.new_object_array(rotated.len() as i32, string_class, JObject::null())?;
    for (index, line) in rotated.iter().enumerate() {
        let element = env.new_string(line)?;
        env.set_object_array_element(&output, index as i32, element)?;
    }
    Ok(output.into_raw())
}

/// Builds an ICMP echo reply for a raw IPv4 packet.
///
/// Returns null for null input, malformed/non-echo packets, JNI errors, or any panic; the
/// caller then uses the Kotlin implementation.
#[no_mangle]
pub extern "system" fn Java_org_torproject_vpn_security_GtorNative_nativeBuildEchoReply(
    mut env: JNIEnv,
    _class: JObject,
    packet: JByteArray,
) -> jbyteArray {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        build_echo_reply(&mut env, &packet)
    }));
    match outcome {
        Ok(Ok(array)) => array,
        _ => std::ptr::null_mut(),
    }
}

fn build_echo_reply(env: &mut JNIEnv, packet: &JByteArray) -> jni::errors::Result<jbyteArray> {
    if packet.is_null() {
        return Ok(std::ptr::null_mut());
    }
    let bytes = env.convert_byte_array(packet)?;
    let Some(reply) = gtor_core::overlay::build_echo_reply(&bytes) else {
        return Ok(std::ptr::null_mut());
    };
    let out = env.byte_array_from_slice(&reply)?;
    Ok(out.into_raw())
}

/// Coarsens a raw error string to a redacted class (`timeout`, `dns`, `bridge`, ...).
///
/// Returns null for null input, JNI errors, or any panic; the caller then uses the Kotlin
/// implementation.
#[no_mangle]
pub extern "system" fn Java_org_torproject_vpn_security_GtorNative_nativeRedactErrorClass(
    mut env: JNIEnv,
    _class: JObject,
    raw: JString,
) -> jstring {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| redact(&mut env, &raw)));
    match outcome {
        Ok(Ok(s)) => s,
        _ => std::ptr::null_mut(),
    }
}

fn redact(env: &mut JNIEnv, raw: &JString) -> jni::errors::Result<jstring> {
    if raw.is_null() {
        return Ok(std::ptr::null_mut());
    }
    let text: String = env.get_string(raw)?.into();
    let class = gtor_core::features::redact_error_class(&text);
    Ok(env.new_string(class)?.into_raw())
}
