// JNI bridge. On Android this wraps the JVM and a Java "Bridge" helper so the
// Rust loop can: run shell commands, collect device info, and dispatch commands
// that need the Android SDK (camera/mic/screen/sms/...) back into Java.
//
// On host (for testing) it degrades to a minimal implementation so the same
// code compiles and the full protocol can be exercised without a device.

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JObject, JString};
    use jni::JavaVM;
    use std::convert::TryFrom;

    // Raw JNI pointer is not Send/Sync; we only ever move it once across a
    // thread spawn, so wrap it in an explicit marker.
    #[derive(Clone, Copy)]
    struct Vmptr(*mut jni::sys::JavaVM);
    unsafe impl Send for Vmptr {}
    unsafe impl Sync for Vmptr {}

    pub struct Jni {
        vm: Vmptr,
        bridge: jni::objects::GlobalRef,
    }

    impl Jni {
        pub fn new(vm: *mut jni::sys::JavaVM, bridge: jni::objects::GlobalRef) -> Self {
            Jni { vm: Vmptr(vm), bridge }
        }

        fn call_string(&self, method: &str, arg: &str) -> Option<String> {
            let vm = unsafe { JavaVM::from_raw(self.vm.0) }.ok()?;
            // attach (no-op if already attached); the JNIEnv borrows `vm`, so
            // everything must happen before we return.
            let mut e = vm.attach_current_thread_permanently().ok()?;
            let s = e.new_string(arg).ok()?;
            let val = jni::objects::JValueGen::from(&s);
            let res = e
                .call_method(
                    &self.bridge,
                    method,
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[val],
                )
                .ok()?;
            let obj: JObject = TryFrom::try_from(res).ok()?;
            let js = JString::from(obj);
            let out = e.get_string(&js).ok()?;
            Some(out.into())
        }

        pub fn exec_shell(&self, cmd: &str) -> (String, String, i32) {
            match self.call_string("execShell", cmd) {
                Some(s) => {
                    if let Ok(v) = crate::json::parse(&s) {
                        let so = v
                            .get("stdout")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let se = v
                            .get("stderr")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let co = v.get("code").and_then(|x| x.to_i64()).unwrap_or(0) as i32;
                        return (so, se, co);
                    }
                    (s, String::new(), 0)
                }
                None => (String::new(), "jni error".to_string(), -1),
            }
        }

        pub fn device_info(&self) -> Vec<u8> {
            match self.call_string("deviceInfo", "") {
                Some(s) => s.into_bytes(),
                None => br#"{"os":"android"}"#.to_vec(),
            }
        }

        pub fn on_command(&self, cmd_json: &str) {
            let _ = self.call_string("onCommand", cmd_json);
        }

        pub fn on_event(&self, event_json: &str) {
            let _ = self.call_string("onEvent", event_json);
        }
    }
}

#[cfg(target_os = "android")]
pub use android::Jni;

// ---- Host stub so the crate compiles and is testable off-device ----
#[cfg(not(target_os = "android"))]
pub struct Jni {
    _p: (),
}

#[cfg(not(target_os = "android"))]
impl Jni {
    pub fn new() -> Self {
        Jni { _p: () }
    }
    pub fn exec_shell(&self, cmd: &str) -> (String, String, i32) {
        let o = std::process::Command::new("/bin/sh").arg("-c").arg(cmd).output();
        match o {
            Ok(o) => (
                String::from_utf8_lossy(&o.stdout).into_owned(),
                String::from_utf8_lossy(&o.stderr).into_owned(),
                o.status.code().unwrap_or(-1),
            ),
            Err(e) => (String::new(), e.to_string(), -1),
        }
    }
    pub fn device_info(&self) -> Vec<u8> {
        br#"{"os":"host","model":"rat-sim"}"#.to_vec()
    }
    pub fn on_command(&self, _cmd_json: &str) {}
    pub fn on_event(&self, _event_json: &str) {}
}
