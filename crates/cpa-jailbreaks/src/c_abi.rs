//! The native C ABI entry points, mirroring `crates/cpa-plugin/src/native.rs` and the
//! Go plugin example (`tests/goplugins/examples/simple/main.go`).
//!
//! ```c
//! typedef struct { void* ptr; size_t len; } cliproxy_buffer;
//! typedef struct { uint32_t abi_version; void* host_ctx; host_call_fn call;
//!                  host_free_fn free_buffer; } cliproxy_host_api;
//! typedef struct { uint32_t abi_version; plugin_call_fn call; plugin_free_fn
//!                  free_buffer; plugin_shutdown_fn shutdown; } cliproxy_plugin_api;
//! int cliproxy_plugin_init(const cliproxy_host_api*, cliproxy_plugin_api*);
//! ```
//!
//! The host `dlsym`s only `cliproxy_plugin_init`, then uses the table the plugin
//! fills. Response buffers are `malloc`'d here and released by the host through
//! `free_buffer` → `libc::free`.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

use crate::handler;

/// `pluginabi.ABIVersion`.
pub const ABI_VERSION: u32 = 1;

#[repr(C)]
pub struct Buffer {
    pub ptr: *mut c_void,
    pub len: usize,
}

type PluginCallFn = unsafe extern "C" fn(*const c_char, *const u8, usize, *mut Buffer) -> c_int;
type PluginFreeFn = unsafe extern "C" fn(*mut c_void, usize);
type PluginShutdownFn = unsafe extern "C" fn();

#[repr(C)]
#[derive(Default)]
pub struct HostApi {
    pub abi_version: u32,
    pub host_ctx: *mut c_void,
    pub call: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *const u8, usize, *mut Buffer) -> c_int>,
    pub free_buffer: Option<unsafe extern "C" fn(*mut c_void, usize)>,
}

#[repr(C)]
#[derive(Default)]
pub struct PluginApi {
    pub abi_version: u32,
    pub call: Option<PluginCallFn>,
    pub free_buffer: Option<PluginFreeFn>,
    pub shutdown: Option<PluginShutdownFn>,
}

/// The process-wide plugin state (config). `cliproxy_plugin_init` runs once per load;
/// the host loads each plugin once.
static STATE: OnceLock<handler::State> = OnceLock::new();

/// `cliproxy_plugin_init`: fill the plugin API table. Returns 0 on success.
///
/// # Safety
/// `host` and `plugin` must be valid pointers to the ABI tables as malloc'd by the
/// host (`crates/cpa-plugin/src/native.rs` lines 201–229).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cliproxy_plugin_init(host: *const HostApi, plugin: *mut PluginApi) -> c_int {
    if plugin.is_null() {
        return 1;
    }
    let _ = host; // No host callbacks are used (host_call stays unused).
    let _ = STATE.get_or_init(handler::State::new);
    unsafe {
        (*plugin).abi_version = ABI_VERSION;
        (*plugin).call = Some(call);
        (*plugin).free_buffer = Some(free_buffer);
        (*plugin).shutdown = Some(shutdown);
    }
    0
}

/// `cliproxy_plugin_api.call`: dispatch one RPC call.
///
/// # Safety
/// `method` must be a NUL-terminated string; `request` must point at `request_len`
/// readable bytes for the call; `response` must be a writable buffer slot.
unsafe extern "C" fn call(
    method: *const c_char,
    request: *const u8,
    request_len: usize,
    response: *mut Buffer,
) -> c_int {
    if !response.is_null() {
        unsafe {
            (*response).ptr = std::ptr::null_mut();
            (*response).len = 0;
        }
    }
    if method.is_null() {
        write_response(response, crate::envelope::error("invalid_method", "method is required"));
        return 1;
    }
    // SAFETY: `method` is a NUL-terminated string owned by the host for the call.
    let method = unsafe { CStr::from_ptr(method) }.to_string_lossy().into_owned();
    let request_bytes = if request.is_null() || request_len == 0 {
        Vec::new()
    } else {
        // SAFETY: the host owns `request_len` readable bytes for the call.
        unsafe { std::slice::from_raw_parts(request, request_len) }.to_vec()
    };
    let state = STATE.get_or_init(handler::State::new);
    let response_bytes = handler::handle(state, &method, &request_bytes);
    let rc = write_response(response, response_bytes.clone());
    // The host treats `rc != 0` with an error envelope as a normal RPC failure and
    // `rc != 0` without one as a transport error (native.rs lines 295–303). So an
    // error envelope returns 1; a success returns the write rc (0 unless malloc
    // failed).
    if crate::envelope::is_error_envelope(&response_bytes) {
        1
    } else {
        rc
    }
}

/// `cliproxy_plugin_api.free_buffer`: release a buffer this plugin allocated.
///
/// # Safety
/// `ptr` must come from this plugin's `libc::malloc` (or be null); `len` is ignored.
unsafe extern "C" fn free_buffer(ptr: *mut c_void, _len: usize) {
    if !ptr.is_null() {
        // SAFETY: ptr came from libc::malloc in write_response.
        unsafe { libc::free(ptr) };
    }
}

/// `cliproxy_plugin_api.shutdown`: no resources to release; the host keeps the image
/// mapped and may retain allocations, as in Go.
unsafe extern "C" fn shutdown() {}

/// Copies `bytes` into a malloc'd response buffer (host owns it from then on) and
/// returns the C call's rc: 1 for a transport-level failure, 0 otherwise.
fn write_response(response: *mut Buffer, bytes: Vec<u8>) -> c_int {
    if response.is_null() || bytes.is_empty() {
        return 0;
    }
    // SAFETY: libc::malloc is valid C allocation; the host frees via free_buffer.
    let ptr = unsafe { libc::malloc(bytes.len()) }.cast::<u8>();
    if ptr.is_null() {
        return 1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        (*response).ptr = ptr.cast();
        (*response).len = bytes.len();
    }
    0
}
