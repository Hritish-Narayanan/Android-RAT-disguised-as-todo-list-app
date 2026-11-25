// Host simulator: behaves exactly like the on-device agent (same Session loop and
// handlers) so we can verify the full C2 protocol against the server without a phone.
//
// Usage:
//   sync-sim --host 127.0.0.1 --port 8443 --code 1234567890 [--once]
//
// `--once` runs a single cycle then exits (handy for tests); default is the forever loop.

use std::env;
use sync::{Session};

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = env::args().collect();
    if let Some(i) = a.iter().position(|x| x == name) {
        a.get(i + 1).cloned()
    } else {
        None
    }
}

fn has(name: &str) -> bool {
    env::args().any(|x| x == name)
}

fn main() {
    let host = arg("--host").unwrap_or_else(|| "127.0.0.1".into());
    let port: u16 = arg("--port").unwrap_or_else(|| "8443".into()).parse().unwrap_or(8443);
    let code = arg("--code").unwrap_or_else(|| "1234567890".into());
    let once = has("--once");

    let s = Session {
        code: code.clone(),
        host: host.clone(),
        port,
        path: "/sync".to_string(),
        interval: 4000,
        poll_secs: 12,
        jni: None, // host: handlers use local shell/files directly
    };

    eprintln!("[sim] connecting to {}:{}", host, port);
    if once {
        match s.run_cycle() {
            Ok(n) => eprintln!("[sim] cycle done, processed {}", n),
            Err(e) => eprintln!("[sim] cycle error: {}", e),
        }
    } else {
        s.run_forever();
    }
}
