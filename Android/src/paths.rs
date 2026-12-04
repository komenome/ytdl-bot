use std::path::{Path, PathBuf};

/// Directory used for internal application data (history, settings).
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = android::internal_files_dir() {
            return dir;
        }
    }

    fallback_data_dir()
}

/// Directory used to store downloaded media.
pub fn downloads_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = android::external_files_dir() {
            return dir.join("TubeGrab");
        }
        if let Some(dir) = android::internal_files_dir() {
            return dir.join("Downloads");
        }
    }

    fallback_data_dir().join("Downloads")
}

/// Last-resort directory when the platform-specific location is unavailable.
fn fallback_data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        // The Android working directory is usually `/`, which is not writable.
        std::env::temp_dir().join("tubegrab")
    }

    #[cfg(not(target_os = "android"))]
    {
        desktop_data_dir()
    }
}

pub fn ensure_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

fn desktop_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TUBEGRAB_DATA_DIR") {
        return PathBuf::from(dir);
    }

    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tubegrab-data")
}

/// Returns a unique, human friendly file path for a download.
pub fn download_path(title: &str, ext: &str, itag: u16) -> PathBuf {
    let dir = downloads_dir();
    let _ = ensure_dir(&dir);

    let base = sanitize_filename::sanitize(title);
    let base = if base.trim().is_empty() {
        "video".to_string()
    } else {
        base.trim().to_string()
    };

    let ext = if ext.is_empty() { "mp4" } else { ext };
    let candidate = dir.join(format!("{base}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }

    let candidate = dir.join(format!("{base} [{itag}].{ext}"));
    if !candidate.exists() {
        return candidate;
    }

    let mut n = 2;
    loop {
        let candidate = dir.join(format!("{base} [{itag}-{n}].{ext}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

pub fn path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;

    pub fn internal_files_dir() -> Option<PathBuf> {
        call_context_dir("getFilesDir", "()Ljava/io/File;", None)
    }

    pub fn external_files_dir() -> Option<PathBuf> {
        call_context_dir(
            "getExternalFilesDir",
            "(Ljava/lang/String;)Ljava/io/File;",
            Some(""),
        )
    }

    fn call_context_dir(method: &str, sig: &str, arg: Option<&str>) -> Option<PathBuf> {
        // `ndk_context` panics if the Android context has not been initialized.
        // Treat that as a soft failure so the desktop fallback can take over.
        std::panic::catch_unwind(|| call_context_dir_inner(method, sig, arg))
            .ok()
            .flatten()
    }

    fn call_context_dir_inner(method: &str, sig: &str, arg: Option<&str>) -> Option<PathBuf> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let context = unsafe { JObject::from_raw(ctx.context().cast()) };

        let file = if let Some(value) = arg {
            let value = if value.is_empty() {
                JObject::null()
            } else {
                JObject::from(env.new_string(value).ok()?)
            };
            env.call_method(&context, method, sig, &[JValue::Object(&value)])
                .ok()?
                .l()
                .ok()?
        } else {
            env.call_method(&context, method, sig, &[]).ok()?.l().ok()?
        };

        if file.is_null() {
            return None;
        }

        let path = env
            .call_method(&file, "getAbsolutePath", "()Ljava/lang/String;", &[])
            .ok()?
            .l()
            .ok()?;

        let path: String = env.get_string(&JString::from(path)).ok()?.into();
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }
}
