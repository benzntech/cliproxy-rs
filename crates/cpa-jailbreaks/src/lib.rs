//! # cpa-jailbreaks
//!
//! A cliproxy-rs native plugin (C ABI 1, schema 6) that injects jailbreak prompts
//! from the pinned [`togg53192-cmd/jailbreaks`](https://github.com/togg53192-cmd/jailbreaks)
//! collection as the first system message of matching proxied requests.
//!
//! - Capabilities: `request_interceptor` (`request.intercept_before`) and
//!   `management_api` (a `/jailbreaks` resource listing the collection).
//! - Activation: per-model / per-provider / per-prefix mappings in the standard
//!   `plugins.configs.jailbreaks` YAML (see `specs/006-jailbreaks-plugin/` and
//!   `specs/007-jailbreaks-ui/`), with built-in defaults for every provider family.
//! - Requests are passed through byte-for-byte except the injected splice; no
//!   request is ever failed by this plugin.
//!
//! The `cdylib` part (`c_abi.rs`) is the loadable artifact; the rlib part holds the
//! pure, unit-tested logic.

pub mod c_abi;
pub mod config;
pub mod defaults;
pub mod envelope;
pub mod generated;
pub mod handler;
pub mod inject;
pub mod log;
pub mod management;
pub mod manifest;
pub mod mapping;
