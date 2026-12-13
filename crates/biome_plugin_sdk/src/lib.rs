//! Writes the exports of a language plugin: a dprint schema 4 plugin with the
//! Biome lint extension.
//!
//! dprint-core's `generate_plugin_code!` keeps the plugin's state (the shared
//! byte buffer, the file path, the configurations) private, so extension
//! exports can't be added beside it. [`generate_plugin_code!`] replaces it:
//! it emits every schema 4 export with dprint-core's behaviour, so the module
//! still runs unchanged in dprint, plus the lint extension that Biome reads.
//!
//! A plugin implements dprint-core's `SyncPluginHandler` for formatting and
//! [`LintHandler`] for analysis. Use [`types`] for the protocol on both
//! sides of a call. For example, a native test can select a rule and check
//! a diagnostic's UTF-8 byte range before trying the Wasm module.
//!
//! ```
//! use biome_plugin_sdk::{LINT_VERSION, types::{ByteRange, LintRequest}};
//!
//! let request = LintRequest::new(LINT_VERSION)
//!     .with_only(vec!["style/noThing".into()])
//!     .with_max_diagnostics(1);
//! assert_eq!(request.only, ["style/noThing"]);
//!
//! let text = "é thing";
//! let range = ByteRange::new(3, 8).unwrap();
//! assert_eq!(text.get(range.start() as usize..range.end() as usize), Some("thing"));
//! ```
//!
//! The SDK's `formatting` feature must match the `formatting` feature of the
//! plugin's own `dprint-core` dependency, which is on by default, because it
//! adds a field to `SyncFormatRequest`. A plugin that keeps dprint-core's
//! default features enables `biome_plugin_sdk/formatting` too; otherwise the
//! SDK fails to build with a missing `arena_pool` field.
//!
//! The SDK owns the protocol: buffering, JSON, status codes, clearing stored
//! results at the start of every action, and reporting a malformed request as
//! an error instead of a trap. The extension adds exports only, never imports,
//! so dprint, which ignores exports it doesn't know, still loads the module.

use std::path::Path;

/// Shared request, response and diagnostic types for the Biome lint extension.
pub use biome_plugin_types as types;

use biome_plugin_types::{
    Analysis, AnalysisCategory, ConfigIssue, LintInfo, LintInfoRequest, LintRequest,
};
use dprint_core::configuration::{ConfigKeyMap, GlobalConfiguration};
use dprint_core::plugins::CancellationToken;

#[doc(hidden)]
pub use dprint_core;

#[doc(hidden)]
pub mod state;

/// The lint extension version this SDK speaks.
pub const LINT_VERSION: u32 = 1;

/// A file to analyze, with the configuration that applies to it.
pub struct AnalysisInput<'a, Config> {
    /// The path the host sent, with `/` separators. For a given file it is
    /// the same value `format` receives, so a plugin can reuse a parse.
    pub path: &'a Path,
    /// The file's text.
    pub text: &'a str,
    /// The resolved configuration.
    pub config: &'a Config,
    /// Whether the host gave up on the call.
    pub token: &'a dyn CancellationToken,
}

/// The result of `fix_all`.
#[derive(Debug, Default)]
pub struct FixOutcome {
    /// The fixed text, or `None` when no fix changed the file.
    pub text: Option<String>,
    /// The diagnostics that remain, with ranges in the fixed text when
    /// `text` is set and in the input otherwise.
    pub analysis: Analysis,
}

/// The analysis side of a language plugin.
///
/// Only `lint_info` and `lint` are required. Plain syntax checks use
/// [`Self::syntax_diagnostics`] through the lint export. The host discovers
/// optional capabilities from the exports listed in [`generate_plugin_code!`].
/// Implement each advertised method and test it in a Wasm host.
pub trait LintHandler<Config> {
    /// Describes the language and its rules (`get_lint_info`).
    fn lint_info(&mut self, request: &LintInfoRequest) -> LintInfo;

    /// Runs the rules and actions the request selects (`lint`). Errors are
    /// reported to the host as a failed call. The SDK caps returned diagnostics
    /// at `max_diagnostics`. Stop building them early where possible and keep
    /// `has_errors` accurate even when the limit is zero.
    fn lint(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Config>,
    ) -> Result<Analysis, String>;

    /// Applies the fixes selected by the request's fix mode (`fix_all`).
    /// Needs the `fix_all` capability. A diagnostic limit caps reporting only.
    /// Apply all eligible fixes and compute remaining ranges in the resulting text.
    fn fix_all(
        &mut self,
        request: &LintRequest,
        input: AnalysisInput<'_, Config>,
    ) -> Result<FixOutcome, String> {
        let _ = (request, input);
        Err(unsupported("fix_all"))
    }

    /// Checks the whole file for syntax errors. Biome supplies a diagnostic
    /// limit even for this check. The default passes it to [`Self::lint`].
    /// The SDK also caps the output of overrides and preserves `has_errors`.
    /// Requests with ranges, filters, actions or fix options go to [`Self::lint`]
    /// with the original request.
    fn syntax_diagnostics(&mut self, input: AnalysisInput<'_, Config>) -> Result<Analysis, String> {
        let mut request =
            LintRequest::new(LINT_VERSION).with_categories(vec![AnalysisCategory::Syntax]);
        request.max_diagnostics = state::SYNTAX_LIMIT.get();
        self.lint(&request, input)
    }

    /// Returns the plugin's syntax tree as text (`debug_tree`). Needs the
    /// `debug_tree` capability.
    fn debug_tree(&mut self, input: AnalysisInput<'_, Config>) -> Result<String, String> {
        let _ = input;
        Err(unsupported("debug_tree"))
    }

    /// Returns the plugin's formatter intermediate representation as text
    /// (`debug_formatter_ir`). Needs the `debug_formatter_ir` capability.
    fn debug_formatter_ir(&mut self, input: AnalysisInput<'_, Config>) -> Result<String, String> {
        let _ = input;
        Err(unsupported("debug_formatter_ir"))
    }

    /// Returns structured problems with the configuration
    /// (`get_config_issues`). Needs the `config_issues` capability.
    /// Biome treats every dprint configuration diagnostic as fatal. Use
    /// structured warnings alone for issues that allow the plugin to load.
    fn config_issues(
        &mut self,
        raw: &ConfigKeyMap,
        global: &GlobalConfiguration,
        config: &Config,
    ) -> Vec<ConfigIssue> {
        let _ = (raw, global, config);
        Vec::new()
    }
}

fn unsupported(export: &str) -> String {
    format!("this plugin does not implement `{export}`")
}

/// Emits the exports of a language plugin.
///
/// ```text
/// generate_plugin_code!(Handler, create_expr);
/// generate_plugin_code!(Handler, create_expr, ConfigType);
/// generate_plugin_code!(Handler, create_expr, ConfigType; fix_all, debug_tree);
/// ```
///
/// `Handler` implements dprint-core's `SyncPluginHandler<ConfigType>` and
/// [`LintHandler<ConfigType>`]; `ConfigType` defaults to `Configuration`.
/// `ConfigType` must serialize to a JSON object, as dprint requires of a
/// resolved configuration: a unit struct serializes to `null`, while
/// `struct Configuration {}` serializes to `{}`.
/// The optional list names the capabilities whose exports are emitted:
/// `fix_all`, `debug_tree`, `debug_formatter_ir` and `config_issues`.
///
/// Build the plugin as a `cdylib` for `wasm32-unknown-unknown`. The macro
/// emits no exports on native or WASI targets, even when the host accepts
/// WASI imports from other formatters.
#[macro_export]
macro_rules! generate_plugin_code {
    ($handler:ident, $create:expr) => {
        $crate::generate_plugin_code!($handler, $create, Configuration;);
    };
    ($handler:ident, $create:expr, $config:ident) => {
        $crate::generate_plugin_code!($handler, $create, $config;);
    };
    ($handler:ident, $create:expr, $config:ident; $($capability:ident),* $(,)?) => {
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        const _: () = {
            static STATE: $crate::state::PluginState<$handler, $config> =
                $crate::state::PluginState::new(|| $create);

            // dprint schema 4

            $crate::generate_plugin_code!(@forward STATE;
                set_override_config();
                set_file_path();
                get_formatted_text() -> usize;
                get_error_text() -> usize;
                get_plugin_info() -> usize;
                get_license_text() -> usize;
                get_resolved_config(config_id: u32) -> usize;
                get_config_diagnostics(config_id: u32) -> usize;
                get_config_file_matching(config_id: u32) -> usize;
                register_config(config_id: u32);
                release_config(config_id: u32);
                check_config_updates() -> usize;
                get_shared_bytes_ptr() -> *const u8;
                clear_shared_bytes(size: usize) -> *const u8;
            );

            #[unsafe(no_mangle)]
            pub fn format(config_id: u32) -> u8 {
                STATE.format(config_id, None)
            }

            #[unsafe(no_mangle)]
            pub fn format_range(config_id: u32, range_start: u32, range_end: u32) -> u8 {
                STATE.format(config_id, Some(range_start as usize..range_end as usize))
            }

            #[unsafe(no_mangle)]
            pub fn dprint_plugin_version_4() -> u32 {
                $crate::dprint_core::plugins::wasm::PLUGIN_SYSTEM_SCHEMA_VERSION
            }

            // Biome lint extension

            #[unsafe(no_mangle)]
            pub fn biome_plugin_version_1() -> u32 {
                $crate::LINT_VERSION
            }

            $crate::generate_plugin_code!(@forward STATE;
                get_lint_info() -> usize;
                set_lint_request();
                lint(config_id: u32) -> u32;
                get_lint_diagnostics() -> usize;
            );

            $crate::generate_plugin_code!(@debug_getter STATE; $($capability)*);
            $($crate::__plugin_capability!($capability, STATE);)*
        };
    };
    // Both debug actions share one getter. Stop at the first debug capability.
    (@debug_getter $state:ident; debug_tree $($rest:ident)*) => {
        $crate::generate_plugin_code!(@forward $state; get_debug_text() -> usize;);
    };
    (@debug_getter $state:ident; debug_formatter_ir $($rest:ident)*) => {
        $crate::generate_plugin_code!(@forward $state; get_debug_text() -> usize;);
    };
    (@debug_getter $state:ident; $other:ident $($rest:ident)*) => {
        $crate::generate_plugin_code!(@debug_getter $state; $($rest)*);
    };
    (@debug_getter $state:ident;) => {};
    // Exports with the same signature as their state method.
    (@forward $state:ident; $($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)+) => {
        $(
            #[unsafe(no_mangle)]
            pub fn $name($($arg: $ty),*) $(-> $ret)? {
                $state.$name($($arg),*)
            }
        )+
    };
}

/// Emits the exports of one optional capability.
#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_capability {
    (fix_all, $state:ident) => {
        $crate::generate_plugin_code!(@forward $state;
            fix_all(config_id: u32) -> u32;
            get_fixed_text() -> usize;
        );
    };
    (debug_tree, $state:ident) => {
        #[unsafe(no_mangle)]
        pub fn debug_tree(config_id: u32) -> u32 {
            $state.debug($crate::state::DebugKind::Tree, config_id)
        }
    };
    (debug_formatter_ir, $state:ident) => {
        #[unsafe(no_mangle)]
        pub fn debug_formatter_ir(config_id: u32) -> u32 {
            $state.debug($crate::state::DebugKind::FormatterIr, config_id)
        }
    };
    (config_issues, $state:ident) => {
        $crate::generate_plugin_code!(@forward $state;
            get_config_issues(config_id: u32) -> usize;
        );
    };
    ($unknown:ident, $state:ident) => {
        compile_error!(concat!(
            "Unknown Biome plugin capability `", stringify!($unknown),
            "`. Choose fix_all, debug_tree, debug_formatter_ir or config_issues."
        ));
    };
}
