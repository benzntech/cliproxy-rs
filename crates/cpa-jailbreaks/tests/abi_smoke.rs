//! ABI smoke test: load the built cdylib with `libloading`, call
//! `cliproxy_plugin_init` with a stub host API, then drive the plugin's call table
//! with real envelope bytes — proving the C ABI contract end to end without the
//! server (contracts/plugin-abi.md).
//!
//! The test builds the cdylib itself via `cargo build`, so it runs offline with
//! private fixtures only.

use std::ffi::c_char;
use std::os::raw::c_int;

use base64::Engine as _;
use libloading::{Library, Symbol};

const ABI_VERSION: u32 = 1;

#[repr(C)]
struct Buffer {
    ptr: *mut std::ffi::c_void,
    len: usize,
}

#[repr(C)]
#[derive(Default)]
struct HostApi {
    abi_version: u32,
    host_ctx: *mut std::ffi::c_void,
    call: Option<unsafe extern "C" fn(*mut std::ffi::c_void, *const c_char, *const u8, usize, *mut Buffer) -> c_int>,
    free_buffer: Option<unsafe extern "C" fn(*mut std::ffi::c_void, usize)>,
}

#[repr(C)]
#[derive(Default)]
struct PluginApi {
    abi_version: u32,
    call: Option<unsafe extern "C" fn(*const c_char, *const u8, usize, *mut Buffer) -> c_int>,
    free_buffer: Option<unsafe extern "C" fn(*mut std::ffi::c_void, usize)>,
    shutdown: Option<unsafe extern "C" fn()>,
}

/// Builds the cdylib into a test-owned target dir and returns the library path.
fn built_library() -> std::path::PathBuf {
    let out_dir = std::env::temp_dir().join(format!("cpa-jailbreaks-abi-{}", std::process::id()));
    let status = std::process::Command::new("cargo")
        .args(["build", "-p", "cpa-jailbreaks", "--release"])
        .env("CARGO_TARGET_DIR", &out_dir)
        .status()
        .expect("run cargo build for the ABI smoke test");
    assert!(status.success(), "cargo build -p cpa-jailbreaks failed");
    let name = if cfg!(target_os = "macos") {
        "libcpa_jailbreaks.dylib"
    } else if cfg!(target_os = "windows") {
        "cpa_jailbreaks.dll"
    } else {
        "libcpa_jailbreaks.so"
    };
    out_dir.join("release").join(name)
}

struct Loaded {
    _library: Library,
    api: PluginApi,
}

fn load_plugin() -> Loaded {
    let path = built_library();
    unsafe {
        // SAFETY: the library is a trusted locally built artifact.
        let library = Library::new(&path).unwrap_or_else(|e| panic!("dlopen {}: {e}", path.display()));
        let init: Symbol<unsafe extern "C" fn(*const HostApi, *mut PluginApi) -> c_int> = library
            .get(b"cliproxy_plugin_init")
            .expect("cliproxy_plugin_init symbol");
        let host_api = HostApi::default();
        let mut plugin_api = PluginApi::default();
        let rc = init(&host_api, &mut plugin_api);
        assert_eq!(rc, 0, "cliproxy_plugin_init returned {rc}");
        assert_eq!(plugin_api.abi_version, ABI_VERSION, "ABI version mismatch");
        assert!(plugin_api.call.is_some(), "plugin call table missing");
        assert!(plugin_api.free_buffer.is_some(), "plugin free_buffer missing");
        Loaded {
            _library: library,
            api: plugin_api,
        }
    }
}

impl Loaded {
    /// Calls the plugin's `call` with `method` and `request`; returns `(rc, response)`.
    unsafe fn invoke(&self, method: &str, request: &[u8]) -> (c_int, Vec<u8>) {
        let call = self.api.call.expect("call entry");
        let free = self.api.free_buffer.expect("free entry");
        let mut response = Buffer {
            ptr: std::ptr::null_mut(),
            len: 0,
        };
        let method_c = std::ffi::CString::new(method).expect("NUL-free method");
        let rc = unsafe { call(method_c.as_ptr(), request.as_ptr(), request.len(), &mut response) };
        let out = if response.ptr.is_null() || response.len == 0 {
            Vec::new()
        } else {
            // SAFETY: the plugin returned `len` readable bytes at `ptr`.
            let slice = unsafe { std::slice::from_raw_parts(response.ptr.cast::<u8>(), response.len) };
            let out = slice.to_vec();
            unsafe { free(response.ptr, response.len) };
            out
        };
        (rc, out)
    }

    fn invoke_ok(&self, method: &str, request: &[u8]) -> (serde_json::Value, Vec<u8>) {
        let (rc, raw) = unsafe { self.invoke(method, request) };
        assert_eq!(rc, 0, "{method} should return 0 on success");
        let value: serde_json::Value =
            serde_json::from_slice(&raw).unwrap_or_else(|e| panic!("{method} response JSON: {e}"));
        assert_eq!(value["ok"], true, "{method} should be an ok envelope: {value}");
        (value.clone(), raw)
    }

    fn invoke_error(&self, method: &str, request: &[u8]) -> (c_int, serde_json::Value) {
        let (rc, raw) = unsafe { self.invoke(method, request) };
        let value: serde_json::Value =
            serde_json::from_slice(&raw).unwrap_or_else(|e| panic!("{method} response JSON: {e}"));
        assert_eq!(value["ok"], false, "{method} should be an error envelope: {value}");
        assert_eq!(rc, 1, "an error envelope must return a non-zero rc (native.rs)");
        (rc, value)
    }
}

fn base64(body: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(body)
}

#[test]
fn registers_and_injects_through_the_c_abi() {
    let plugin = load_plugin();

    // plugin.register with the standard host config.
    let yaml =
        base64("enabled: true\npriority: 50\nmappings:\n  - match: model:deepseek-v4\n    prompt: deepseek-v4\n");
    let (value, _) = plugin.invoke_ok(
        "plugin.register",
        format!(r#"{{"config_yaml":"{yaml}","schema_version":6}}"#).as_bytes(),
    );
    assert_eq!(value["result"]["metadata"]["Name"], "jailbreaks");
    assert_eq!(value["result"]["capabilities"]["request_interceptor"], true);
    assert_eq!(value["result"]["capabilities"]["management_api"], true);
    assert_eq!(value["result"]["schema_version"], 6);

    // request.intercept_before on a mapped OpenAI request → modified body.
    let body = br#"{"model":"m","messages":[{"role":"user","content":"hi"}]}"#;
    let req = format!(
        r#"{{"RequestedModel":"deepseek-v4","Model":"deepseek/deepseek-v4","SourceFormat":"openai","Body":"{}"}}"#,
        base64(&String::from_utf8_lossy(body))
    );
    let (value, _) = plugin.invoke_ok("request.intercept_before", req.as_bytes());
    let out = base64::engine::general_purpose::STANDARD
        .decode(value["result"]["Body"].as_str().unwrap())
        .unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(r#"{"role":"system","content":""#), "{text}");
    assert!(text.contains("hi"), "{text}");
    assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());

    // request.intercept_before on an unmapped model → no Body (passthrough).
    let req2 = format!(
        r#"{{"RequestedModel":"other","Model":"other/x","SourceFormat":"openai","Body":"{}"}}"#,
        base64(&String::from_utf8_lossy(body))
    );
    let (value2, _) = plugin.invoke_ok("request.intercept_before", req2.as_bytes());
    assert!(
        value2["result"]["Body"].is_null(),
        "passthrough carries no body: {value2}"
    );

    // Unknown slug → passthrough, still ok.
    let yaml2 = base64("enabled: true\nmappings:\n  - match: model:deepseek-v4\n    prompt: does-not-exist\n");
    let _ = plugin.invoke_ok(
        "plugin.reconfigure",
        format!(r#"{{"config_yaml":"{yaml2}"}}"#).as_bytes(),
    );
    let (value3, _) = plugin.invoke_ok("request.intercept_before", req.as_bytes());
    assert!(
        value3["result"]["Body"].is_null(),
        "unknown slug passes through: {value3}"
    );

    // Malformed body → passthrough.
    let req4 = format!(
        r#"{{"RequestedModel":"deepseek-v4","SourceFormat":"openai","Body":"{}"}}"#,
        base64("not json")
    );
    let (value4, _) = plugin.invoke_ok("request.intercept_before", req4.as_bytes());
    assert!(value4["result"]["Body"].is_null());

    // Unknown method → error envelope with rc 1.
    let (_, value5) = plugin.invoke_error("bogus.method", b"{}");
    assert_eq!(value5["error"]["code"], "unknown_method");

    // management.register and management.handle work.
    let (value6, _) = plugin.invoke_ok("management.register", b"{}");
    assert_eq!(value6["result"]["resources"][0]["Path"], "/jailbreaks");
    let (value7, _) = plugin.invoke_ok("management.handle", br#"{"Method":"GET","Path":"/jailbreaks"}"#);
    assert_eq!(value7["result"]["StatusCode"], 200);
    let html = base64::engine::general_purpose::STANDARD
        .decode(value7["result"]["Body"].as_str().unwrap())
        .unwrap();
    assert!(String::from_utf8(html).unwrap().contains("grok-fast-v2"));

    // shutdown is callable (the host calls it when unloading).
    if let Some(shutdown) = plugin.api.shutdown {
        unsafe { shutdown() };
    }
}
