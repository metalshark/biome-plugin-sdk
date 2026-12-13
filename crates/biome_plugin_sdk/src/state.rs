//! The state of a plugin and the functions its exports call.
//!
//! The dprint half follows `dprint_core::plugins::wasm::WasmPluginState` of
//! dprint-core 0.80.0 (MIT, Copyright (c) 2019 David Sherret; the licence is
//! in `LICENSE-dprint-core`), so a plugin behaves as it would with
//! dprint-core's own macro. The lint extension shares its shared buffer, file
//! path, configurations and error text.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, Ref, RefCell};
use std::path::PathBuf;

use biome_plugin_types::{Analysis, AnalysisCategory, LintInfoRequest, LintRequest};
use dprint_core::configuration::ConfigKeyMap;
use dprint_core::plugins::wasm::JsonResponse;
use dprint_core::plugins::{
    CancellationToken, CheckConfigUpdatesMessage, FormatConfigId, FormatError, FormatRange,
    FormatResult, PluginResolveConfigurationResult, RawFormatConfig, SyncFormatRequest,
    SyncHostFormatRequest, SyncPluginHandler,
};

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
use simdutf8::basic::from_utf8;
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
use std::str::from_utf8;

use crate::{AnalysisInput, LINT_VERSION, LintHandler};

/// Which debug output `debug` produces.
#[derive(Clone, Copy, Debug)]
pub enum DebugKind {
    /// The plugin's syntax tree.
    Tree,
    /// The plugin's formatter intermediate representation.
    FormatterIr,
}

/// The state behind the exports that [`generate_plugin_code!`] emits.
///
/// [`generate_plugin_code!`]: crate::generate_plugin_code
///
/// Native callers cannot share this state between threads.
/// ```compile_fail,E0277
/// fn requires_sync<T: Sync>() {}
/// requires_sync::<biome_plugin_sdk::state::PluginState<(), ()>>();
/// ```
pub struct PluginState<Plugin, Config: Clone + serde::Serialize> {
    create_plugin: fn() -> Plugin,
    plugin: OnceCell<RefCell<Plugin>>,
    shared_bytes: RefCell<Vec<u8>>,
    override_config: RefCell<Option<ConfigKeyMap>>,
    file_path: RefCell<Option<PathBuf>>,
    formatted_text: RefCell<Option<Vec<u8>>>,
    error_text: RefCell<Option<String>>,
    configs: RefCell<ConfigIdMap<RegisteredConfig<Config>>>,
    #[cfg(feature = "formatting")]
    arena_pool: OnceCell<dprint_core::formatting::ArenaPool>,
    /// The request from `set_lint_request`, or why it couldn't be read.
    lint_request: RefCell<Option<Result<LintRequest, String>>>,
    lint_diagnostics: RefCell<Option<Vec<u8>>>,
    fixed_text: RefCell<Option<Vec<u8>>>,
    debug_text: RefCell<Option<Vec<u8>>>,
}

// SAFETY: Only single-threaded Wasm guests use a shared static for the exports.
#[cfg(all(
    target_arch = "wasm32",
    target_os = "unknown",
    not(target_feature = "atomics")
))]
unsafe impl<Plugin, Config: Clone + serde::Serialize> Sync for PluginState<Plugin, Config> {}

impl<Plugin, Config: Clone + serde::Serialize> PluginState<Plugin, Config> {
    pub const fn new(create_plugin: fn() -> Plugin) -> Self {
        Self {
            create_plugin,
            plugin: OnceCell::new(),
            shared_bytes: RefCell::new(Vec::new()),
            override_config: RefCell::new(None),
            file_path: RefCell::new(None),
            formatted_text: RefCell::new(None),
            error_text: RefCell::new(None),
            configs: RefCell::new(ConfigIdMap::new()),
            #[cfg(feature = "formatting")]
            arena_pool: OnceCell::new(),
            lint_request: RefCell::new(None),
            lint_diagnostics: RefCell::new(None),
            fixed_text: RefCell::new(None),
            debug_text: RefCell::new(None),
        }
    }
}

impl<Plugin: SyncPluginHandler<Config>, Config: Clone + serde::Serialize>
    PluginState<Plugin, Config>
{
    // FORMATTING

    pub fn set_override_config(&self) {
        let bytes = self.take_shared_bytes();
        let config = serde_json::from_slice(&bytes).unwrap();
        *self.override_config.borrow_mut() = Some(config);
    }

    pub fn set_file_path(&self) {
        let mut text = self.take_shared_bytes_string();
        if text.contains('\\') {
            text = text.replace('\\', "/");
        }
        *self.file_path.borrow_mut() = Some(PathBuf::from(text));
    }

    pub fn format(&self, config_id: u32, range: FormatRange) -> u8 {
        self.clear_results();
        let config_id = FormatConfigId::from_raw(config_id);
        let resolved;
        let override_config = self.override_config.borrow_mut().take();
        let config = match override_config {
            Some(override_config) => Cow::Owned(
                self.resolve_config(
                    &self.configs.borrow().get(config_id).unwrap().raw,
                    override_config,
                )
                .config,
            ),
            None => {
                resolved = self.required_config(config_id);
                Cow::Borrowed(&resolved.config)
            }
        };
        let file_path = self
            .file_path
            .borrow_mut()
            .take()
            .expect("Expected the file path to be set.");
        let file_bytes = self.take_shared_bytes();

        let request = SyncFormatRequest::<Config> {
            file_path: &file_path,
            file_bytes,
            config: &config,
            config_id,
            range,
            token: &HostCancellationToken,
            #[cfg(feature = "formatting")]
            arena_pool: self.arena_pool.get_or_init(Default::default),
        };
        let result = self
            .plugin()
            .borrow_mut()
            .format(request, |request| self.format_with_host(request));
        match result {
            Ok(None) => 0,
            Ok(Some(formatted_text)) => {
                *self.formatted_text.borrow_mut() = Some(formatted_text);
                1
            }
            Err(err) => {
                *self.error_text.borrow_mut() = Some(err.to_string());
                2
            }
        }
    }

    pub fn get_formatted_text(&self) -> usize {
        let formatted_text = self
            .formatted_text
            .borrow_mut()
            .take()
            .expect("Expected to have formatted text.");
        self.set_shared_bytes(formatted_text)
    }

    pub fn get_error_text(&self) -> usize {
        let error_text = self
            .error_text
            .borrow_mut()
            .take()
            .expect("Expected to have error text.");
        self.set_shared_bytes(error_text.into_bytes())
    }

    // INFORMATION & CONFIGURATION

    pub fn get_plugin_info(&self) -> usize {
        let plugin_info = self.plugin().borrow_mut().plugin_info();
        self.set_shared_bytes(serde_json::to_vec(&plugin_info).unwrap())
    }

    pub fn get_license_text(&self) -> usize {
        let license_text = self.plugin().borrow_mut().license_text();
        self.set_shared_bytes(license_text.into_bytes())
    }

    pub fn get_resolved_config(&self, config_id: u32) -> usize {
        let result = self.required_config(FormatConfigId::from_raw(config_id));
        self.write_config_json(&result.config)
    }

    pub fn get_config_diagnostics(&self, config_id: u32) -> usize {
        let result = self.required_config(FormatConfigId::from_raw(config_id));
        self.write_config_json(&result.diagnostics)
    }

    pub fn get_config_file_matching(&self, config_id: u32) -> usize {
        let result = self.required_config(FormatConfigId::from_raw(config_id));
        self.write_config_json(&result.file_matching)
    }

    fn write_config_json(&self, value: &impl serde::Serialize) -> usize {
        let mut bytes = self.shared_bytes.borrow_mut();
        reset_buffer(&mut bytes, 0);
        serde_json::to_writer(&mut *bytes, value).unwrap();
        bytes.len()
    }

    // INITIALIZATION

    pub fn register_config(&self, config_id: u32) {
        let config_id = FormatConfigId::from_raw(config_id);
        let mut bytes = self.shared_bytes.borrow_mut();
        let raw = serde_json::from_slice(&bytes).unwrap();
        reset_buffer(&mut bytes, 0);
        self.configs.borrow_mut().insert(
            config_id,
            RegisteredConfig {
                raw,
                resolved: OnceCell::new(),
            },
        );
    }

    pub fn release_config(&self, config_id: u32) {
        self.configs
            .borrow_mut()
            .remove(FormatConfigId::from_raw(config_id));
    }

    pub fn check_config_updates(&self) -> usize {
        let bytes = self.take_shared_bytes();
        let response = match self.try_check_config_updates(&bytes) {
            Ok(value) => JsonResponse::Ok(value),
            Err(err) => JsonResponse::Err(err.to_string()),
        };
        self.set_shared_bytes(serde_json::to_vec(&response).unwrap())
    }

    // LOW LEVEL SENDING AND RECEIVING

    pub fn get_shared_bytes_ptr(&self) -> *const u8 {
        self.shared_bytes.borrow().as_ptr()
    }

    pub fn clear_shared_bytes(&self, size: usize) -> *const u8 {
        let mut shared_bytes = self.shared_bytes.borrow_mut();
        reset_buffer(&mut shared_bytes, size);
        shared_bytes.as_mut_ptr()
    }

    fn plugin(&self) -> &RefCell<Plugin> {
        self.plugin
            .get_or_init(|| RefCell::new((self.create_plugin)()))
    }

    fn format_with_host(&self, request: SyncHostFormatRequest) -> FormatResult {
        let file_path = request.file_path.to_string_lossy();
        let override_config = if request.override_config.is_empty() {
            Cow::Borrowed("")
        } else {
            Cow::Owned(serde_json::to_string(request.override_config).unwrap())
        };
        let range = request.range.unwrap_or(0..request.file_bytes.len());

        // SAFETY: the pointers and lengths are valid for the duration of the call
        let result = unsafe {
            host::host_format(
                file_path.as_ptr(),
                file_path.len() as u32,
                range.start as u32,
                range.end as u32,
                override_config.as_ptr(),
                override_config.len() as u32,
                request.file_bytes.as_ptr(),
                request.file_bytes.len() as u32,
            )
        };
        match result {
            0 => Ok(None),
            1 => {
                // SAFETY: a host function without arguments
                let length = unsafe { host::host_get_formatted_text() };
                Ok(Some(self.get_bytes_from_host(length)))
            }
            2 => {
                // SAFETY: a host function without arguments
                let length = unsafe { host::host_get_error_text() };
                let error_text = String::from_utf8(self.get_bytes_from_host(length)).unwrap();
                Err(FormatError::new(error_text))
            }
            value => panic!("unknown host format value: {value}"),
        }
    }

    fn get_bytes_from_host(&self, length: u32) -> Vec<u8> {
        let ptr = self.clear_shared_bytes(length as usize);
        // SAFETY: the host writes `length` bytes to the buffer that was just allocated
        unsafe { host::host_write_buffer(ptr) };
        self.take_shared_bytes()
    }

    // dprint requires a registered id. Biome actions report missing ids to the host.
    fn required_config(
        &self,
        id: FormatConfigId,
    ) -> Ref<'_, PluginResolveConfigurationResult<Config>> {
        self.resolved_config(id)
            .unwrap_or_else(|| panic!("Plugin must have config set before use (id: {id:?})."))
    }

    fn resolved_config(
        &self,
        id: FormatConfigId,
    ) -> Option<Ref<'_, PluginResolveConfigurationResult<Config>>> {
        Ref::filter_map(self.configs.borrow(), |configs| {
            configs.get(id).map(|entry| self.resolve_entry(entry))
        })
        .ok()
    }

    fn resolve_entry<'a>(
        &self,
        entry: &'a RegisteredConfig<Config>,
    ) -> &'a PluginResolveConfigurationResult<Config> {
        entry
            .resolved
            .get_or_init(|| self.resolve_config(&entry.raw, ConfigKeyMap::new()))
    }

    fn resolve_config(
        &self,
        config: &RawFormatConfig,
        override_config: ConfigKeyMap,
    ) -> PluginResolveConfigurationResult<Config> {
        let mut plugin_config = config.plugin.clone();
        for (key, value) in override_config {
            plugin_config.insert(key, value);
        }
        self.plugin()
            .borrow_mut()
            .resolve_config(plugin_config, &config.global)
    }

    fn try_check_config_updates(&self, bytes: &[u8]) -> Result<serde_json::Value, FormatError> {
        let message: CheckConfigUpdatesMessage = serde_json::from_slice(bytes)?;
        let result = self.plugin().borrow().check_config_updates(message)?;
        Ok(serde_json::to_value(&result)?)
    }

    fn take_shared_bytes_string(&self) -> String {
        String::from_utf8(self.take_shared_bytes()).unwrap()
    }

    fn take_shared_bytes(&self) -> Vec<u8> {
        std::mem::take(&mut *self.shared_bytes.borrow_mut())
    }

    fn set_shared_bytes(&self, bytes: Vec<u8>) -> usize {
        let length = bytes.len();
        *self.shared_bytes.borrow_mut() = bytes;
        length
    }

    /// Clears every stored result, so a getter never returns the result of an
    /// earlier action.
    fn clear_results(&self) {
        self.formatted_text.borrow_mut().take();
        self.error_text.borrow_mut().take();
        self.lint_diagnostics.borrow_mut().take();
        self.fixed_text.borrow_mut().take();
        self.debug_text.borrow_mut().take();
    }

    /// Moves a stored result into the shared buffer. Returns 0 when nothing
    /// is stored, where dprint's own getters trap.
    fn take_result(&self, slot: &RefCell<Option<Vec<u8>>>) -> usize {
        match slot.borrow_mut().take() {
            Some(bytes) => self.set_shared_bytes(bytes),
            None => 0,
        }
    }

    fn fail(&self, message: String) -> u32 {
        *self.error_text.borrow_mut() = Some(message);
        2
    }
}

// The original syntax hook has no request argument. Scope its budget to this
// synchronous call so the default implementation can stop building diagnostics.
thread_local! {
    pub(super) static SYNTAX_LIMIT: Cell<Option<u32>> = const { Cell::new(None) };
}

struct RestoreSyntaxLimit(Option<u32>);

impl Drop for RestoreSyntaxLimit {
    fn drop(&mut self) {
        SYNTAX_LIMIT.set(self.0);
    }
}

// Biome adds a reporting limit even to its plain syntax checks.
fn is_whole_file_syntax(request: &LintRequest) -> bool {
    request.categories == [AnalysisCategory::Syntax]
        && request.ranges.is_empty()
        && request.only.is_empty()
        && request.skip.is_empty()
        && !request.actions
        && request.suppression_reason.is_none()
        && request.fix_mode.is_none()
}

// Handlers can stop reporting early. Enforce the budget even when they don't.
fn cap_diagnostics(analysis: &mut Analysis, request: &LintRequest) {
    if let Some(limit) = request.max_diagnostics {
        analysis.diagnostics.truncate(limit as usize);
    }
}

/// The lint extension.
impl<Plugin, Config> PluginState<Plugin, Config>
where
    Plugin: SyncPluginHandler<Config> + LintHandler<Config>,
    Config: Clone + serde::Serialize,
{
    pub fn get_lint_info(&self) -> usize {
        let bytes = self.take_shared_bytes();
        let request =
            serde_json::from_slice(&bytes).unwrap_or_else(|_| LintInfoRequest::new(LINT_VERSION));
        let info = self.plugin().borrow_mut().lint_info(&request);
        self.set_shared_bytes(serde_json::to_vec(&info).unwrap_or_default())
    }

    pub fn set_lint_request(&self) {
        let bytes = self.take_shared_bytes();
        let parsed = serde_json::from_slice::<LintRequest>(&bytes);
        let version = match &parsed {
            Ok(request) => request.version,
            // A newer protocol may contain fields we cannot decode.
            Err(_) => LintRequest::peek_version(&bytes),
        };
        let request = match version {
            Some(version) if version != LINT_VERSION => Err(format!(
                "the host sent a version {version} request; this plugin speaks version {LINT_VERSION}"
            )),
            _ => parsed.map_err(|error| format!("the host sent a malformed request: {error}")),
        };
        *self.lint_request.borrow_mut() = Some(request);
    }

    pub fn lint(&self, config_id: u32) -> u32 {
        self.analyze(config_id, |plugin, request, input| {
            let mut analysis = if is_whole_file_syntax(request) {
                let _restore = RestoreSyntaxLimit(SYNTAX_LIMIT.replace(request.max_diagnostics));
                plugin.syntax_diagnostics(input)?
            } else {
                plugin.lint(request, input)?
            };
            cap_diagnostics(&mut analysis, request);
            if analysis.diagnostics.is_empty() && !analysis.has_errors {
                return Ok(0);
            }
            self.store_analysis(&analysis)?;
            Ok(1)
        })
    }

    pub fn get_lint_diagnostics(&self) -> usize {
        self.take_result(&self.lint_diagnostics)
    }

    pub fn fix_all(&self, config_id: u32) -> u32 {
        self.analyze(config_id, |plugin, request, input| {
            let mut outcome = plugin.fix_all(request, input)?;
            cap_diagnostics(&mut outcome.analysis, request);
            self.store_analysis(&outcome.analysis)?;
            let Some(text) = outcome.text else {
                return Ok(0);
            };
            *self.fixed_text.borrow_mut() = Some(text.into_bytes());
            Ok(1)
        })
    }

    pub fn get_fixed_text(&self) -> usize {
        self.take_result(&self.fixed_text)
    }

    pub fn debug(&self, kind: DebugKind, config_id: u32) -> u32 {
        self.analyze(config_id, |plugin, _, input| {
            let text = match kind {
                DebugKind::Tree => plugin.debug_tree(input)?,
                DebugKind::FormatterIr => plugin.debug_formatter_ir(input)?,
            };
            *self.debug_text.borrow_mut() = Some(text.into_bytes());
            Ok(1)
        })
    }

    pub fn get_debug_text(&self) -> usize {
        self.take_result(&self.debug_text)
    }

    pub fn get_config_issues(&self, config_id: u32) -> usize {
        let config_id = FormatConfigId::from_raw(config_id);
        let configs = self.configs.borrow();
        let Some(entry) = configs.get(config_id) else {
            return 0;
        };
        let raw = &entry.raw;
        let resolved = self.resolve_entry(entry);
        let issues =
            self.plugin()
                .borrow_mut()
                .config_issues(&raw.plugin, &raw.global, &resolved.config);
        self.set_shared_bytes(serde_json::to_vec(&issues).unwrap_or_default())
    }

    /// Runs one analysis action: clears stored results, reads the request,
    /// the file path and the text, and turns an error into status code 2.
    fn analyze(
        &self,
        config_id: u32,
        action: impl FnOnce(&mut Plugin, &LintRequest, AnalysisInput<'_, Config>) -> Result<u32, String>,
    ) -> u32 {
        self.clear_results();
        let request = self.lint_request.borrow_mut().take();
        let file_path = self.file_path.borrow_mut().take();
        let bytes = self.take_shared_bytes();
        let request = match request {
            Some(Ok(request)) => request,
            Some(Err(message)) => return self.fail(message),
            None => {
                return self
                    .fail("the host called the action without `set_lint_request`".to_string());
            }
        };
        let Some(file_path) = file_path else {
            return self.fail("the host called the action without `set_file_path`".to_string());
        };
        let text = match from_utf8(&bytes) {
            Ok(text) => text,
            Err(_) => return self.fail("the file is not valid UTF-8".to_string()),
        };
        let config_id = FormatConfigId::from_raw(config_id);
        let Some(resolved) = self.resolved_config(config_id) else {
            return self.fail(format!(
                "configuration {} is not registered",
                config_id.as_raw()
            ));
        };
        let input = AnalysisInput {
            path: &file_path,
            text,
            config: &resolved.config,
            token: &HostCancellationToken,
        };
        let result = action(&mut self.plugin().borrow_mut(), &request, input);
        result.unwrap_or_else(|message| self.fail(message))
    }

    fn store_analysis(&self, analysis: &Analysis) -> Result<(), String> {
        let bytes = serde_json::to_vec(analysis)
            .map_err(|error| format!("the plugin's result can't be serialized: {error}"))?;
        *self.lint_diagnostics.borrow_mut() = Some(bytes);
        Ok(())
    }
}

#[derive(Debug)]
struct HostCancellationToken;

impl CancellationToken for HostCancellationToken {
    fn is_cancelled(&self) -> bool {
        // SAFETY: a host function without arguments
        unsafe { host::host_has_cancelled() == 1 }
    }
}

// Keep small buffers across configuration calls, but release large results.
fn reset_buffer(bytes: &mut Vec<u8>, size: usize) {
    if size > bytes.capacity() || bytes.capacity() > 1024 {
        *bytes = vec![0; size];
    } else {
        bytes.clear();
        bytes.resize(size, 0);
    }
}

/// Replacing a registration also discards its lazily resolved configuration.
struct RegisteredConfig<Config: Clone + serde::Serialize> {
    raw: RawFormatConfig,
    resolved: OnceCell<PluginResolveConfigurationResult<Config>>,
}

/// A sorted map keyed by config id.
///
/// A plugin only holds a few configs at a time, so a vec is used
/// instead of a hash map in order to keep the plugin small.
struct ConfigIdMap<T>(Vec<(FormatConfigId, T)>);

impl<T> ConfigIdMap<T> {
    const fn new() -> Self {
        Self(Vec::new())
    }

    fn index(&self, id: FormatConfigId) -> Result<usize, usize> {
        self.0
            .binary_search_by_key(&id.as_raw(), |(key, _)| key.as_raw())
    }

    fn get(&self, id: FormatConfigId) -> Option<&T> {
        self.index(id).ok().map(|i| &self.0[i].1)
    }

    fn insert(&mut self, id: FormatConfigId, value: T) {
        match self.index(id) {
            Ok(i) => self.0[i].1 = value,
            Err(i) => self.0.insert(i, (id, value)),
        }
    }

    fn remove(&mut self, id: FormatConfigId) {
        if let Ok(i) = self.index(id) {
            self.0.remove(i);
        }
    }
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod host {
    #[link(wasm_import_module = "dprint")]
    unsafe extern "C" {
        pub fn host_has_cancelled() -> i32;
        pub fn host_write_buffer(pointer: *const u8);
        pub fn host_format(
            file_path_ptr: *const u8,
            file_path_len: u32,
            start_range: u32,
            end_range: u32,
            override_config_ptr: *const u8,
            override_config_len: u32,
            file_text_ptr: *const u8,
            file_text_len: u32,
        ) -> u8;
        pub fn host_get_formatted_text() -> u32;
        pub fn host_get_error_text() -> u32;
    }
}

/// Stand-ins for dprint's host functions, so the state can be tested on the
/// build machine. Nothing is ever cancelled and embedded formatting fails.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod host {
    const ERROR: &[u8] = b"embedded formatting needs a dprint host";

    pub unsafe fn host_has_cancelled() -> i32 {
        0
    }

    pub unsafe fn host_write_buffer(pointer: *const u8) {
        // SAFETY: the caller allocated `ERROR.len()` bytes at `pointer`, the
        // length `host_get_error_text` returned.
        unsafe { std::ptr::copy_nonoverlapping(ERROR.as_ptr(), pointer.cast_mut(), ERROR.len()) };
    }

    #[expect(clippy::too_many_arguments, reason = "dprint's host function")]
    pub unsafe fn host_format(
        _file_path_ptr: *const u8,
        _file_path_len: u32,
        _start_range: u32,
        _end_range: u32,
        _override_config_ptr: *const u8,
        _override_config_len: u32,
        _file_text_ptr: *const u8,
        _file_text_len: u32,
    ) -> u8 {
        2
    }

    pub unsafe fn host_get_formatted_text() -> u32 {
        0
    }

    pub unsafe fn host_get_error_text() -> u32 {
        ERROR.len() as u32
    }
}

#[cfg(test)]
#[path = "state.tests.rs"]
mod tests;
