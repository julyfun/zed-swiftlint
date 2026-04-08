use std::{env, fs};

use zed::LanguageServerId;
use zed_extension_api::{self as zed, settings::LspSettings, serde_json, Result};

const SERVER_BUNDLE_PATH: &str = "swiftlint-lsp.generated.js";
const SERVER_BUNDLE_SOURCE: &str = include_str!("../server/swiftlint-lsp.js");

struct SwiftLintUserSettings {
    strict: bool,
    additional_parameters: Vec<String>,
}

impl Default for SwiftLintUserSettings {
    fn default() -> Self {
        Self {
            strict: false,
            additional_parameters: Vec::new(),
        }
    }
}

struct SwiftLintExtension {}

impl SwiftLintExtension {
    fn server_script_path(&self) -> Result<String> {
        let cwd = env::current_dir()
            .map_err(|err| format!("failed to resolve current directory: {err}"))?;
        let script_path = cwd.join(SERVER_BUNDLE_PATH);
        fs::write(&script_path, SERVER_BUNDLE_SOURCE)
            .map_err(|err| format!("failed to write bundled language server script: {err}"))?;
        Ok(script_path.to_string_lossy().to_string())
    }

    fn default_initialization_options() -> serde_json::Value {
        let settings = SwiftLintUserSettings::default();
        Self::default_initialization_options_with_settings(&settings)
    }

    fn default_initialization_options_with_settings(
        settings: &SwiftLintUserSettings,
    ) -> serde_json::Value {
        serde_json::json!({
            "swiftlint": {
                "strict": settings.strict,
                "additionalParameters": settings.additional_parameters
            }
        })
    }

    fn user_settings_from_lsp_settings(
        lsp_settings: &LspSettings,
    ) -> SwiftLintUserSettings {
        let mut settings = SwiftLintUserSettings::default();
        let Some(raw_settings) = lsp_settings.settings.as_ref() else {
            return settings;
        };

        if let Some(strict) = raw_settings.get("strict").and_then(|value| value.as_bool()) {
            settings.strict = strict;
        }

        let params = raw_settings
            .get("additionalParameters")
            .or_else(|| raw_settings.get("additional_parameters"))
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();

        for item in params {
            if let Some(parameter) = item.as_str() {
                settings.additional_parameters.push(parameter.to_string());
            }
        }

        settings
    }
}

impl zed::Extension for SwiftLintExtension {
    fn new() -> Self {
        Self {}
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &LanguageServerId,
        _worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let server_path = self.server_script_path()?;

        Ok(zed::Command {
            command: zed::node_binary_path()?,
            args: vec![
                server_path,
                "--stdio".to_string(),
            ],
            env: Default::default(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<serde_json::Value>> {
        let lsp_settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree).ok();
        let maybe_user_opts = lsp_settings
            .as_ref()
            .and_then(|settings| settings.initialization_options.clone());

        let options = match (maybe_user_opts, lsp_settings.as_ref()) {
            (Some(value), _) => value,
            (None, Some(settings)) => {
                let user_settings = Self::user_settings_from_lsp_settings(settings);
                Self::default_initialization_options_with_settings(&user_settings)
            }
            (None, None) => Self::default_initialization_options(),
        };

        Ok(Some(options))
    }

    fn language_server_workspace_configuration(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<serde_json::Value>> {
        let lsp_settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree).ok();
        let settings = match lsp_settings.as_ref() {
            Some(s) => Self::user_settings_from_lsp_settings(s),
            None => SwiftLintUserSettings::default(),
        };
        Ok(Some(Self::default_initialization_options_with_settings(
            &settings,
        )))
    }
}

zed::register_extension!(SwiftLintExtension);
