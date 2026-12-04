/// Read text from the system clipboard.
pub fn read_clipboard() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        std::panic::catch_unwind(android::read_clipboard)
            .ok()
            .flatten()
    }

    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// Write text to the system clipboard.
pub fn write_clipboard(text: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        std::panic::catch_unwind(|| android::write_clipboard(text))
            .ok()
            .unwrap_or(false)
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        false
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;

    fn with_env<T>(f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> Option<T>) -> Option<T> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let context = unsafe { JObject::from_raw(ctx.context().cast()) };
        f(&mut env, &context)
    }

    pub fn read_clipboard() -> Option<String> {
        with_env(|env, context| {
            let name = env.new_string("clipboard").ok()?;
            let service = env
                .call_method(
                    context,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&JObject::from(name))],
                )
                .ok()?
                .l()
                .ok()?;
            if service.is_null() {
                return None;
            }

            let clip = env
                .call_method(
                    &service,
                    "getPrimaryClip",
                    "()Landroid/content/ClipData;",
                    &[],
                )
                .ok()?
                .l()
                .ok()?;
            if clip.is_null() {
                return None;
            }

            let count = env
                .call_method(&clip, "getItemCount", "()I", &[])
                .ok()?
                .i()
                .ok()?;
            if count <= 0 {
                return None;
            }

            let item = env
                .call_method(
                    &clip,
                    "getItemAt",
                    "(I)Landroid/content/ClipData$Item;",
                    &[JValue::Int(0)],
                )
                .ok()?
                .l()
                .ok()?;
            if item.is_null() {
                return None;
            }

            let text = env
                .call_method(&item, "getText", "()Ljava/lang/CharSequence;", &[])
                .ok()?
                .l()
                .ok()?;
            if text.is_null() {
                return None;
            }

            let text = env
                .call_method(&text, "toString", "()Ljava/lang/String;", &[])
                .ok()?
                .l()
                .ok()?;
            let text: String = env.get_string(&JString::from(text)).ok()?.into();
            (!text.is_empty()).then_some(text)
        })
    }

    pub fn write_clipboard(text: &str) -> bool {
        with_env(|env, context| {
            let name = env.new_string("clipboard").ok()?;
            let service = env
                .call_method(
                    context,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&JObject::from(name))],
                )
                .ok()?
                .l()
                .ok()?;

            let label = env.new_string("TubeGrab").ok()?;
            let value = env.new_string(text).ok()?;
            let clip_class = env.find_class("android/content/ClipData").ok()?;
            let clip = env
                .call_static_method(
                    clip_class,
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[
                        JValue::Object(&JObject::from(label)),
                        JValue::Object(&JObject::from(value)),
                    ],
                )
                .ok()?
                .l()
                .ok()?;

            env.call_method(
                &service,
                "setPrimaryClip",
                "(Landroid/content/ClipData;)V",
                &[JValue::Object(&clip)],
            )
            .ok()?;
            Some(())
        })
        .is_some()
    }
}
