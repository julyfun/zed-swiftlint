use std::{env, fs};

use zed::LanguageServerId;
use zed_extension_api::{self as zed, settings::LspSettings, serde_json, Result};

const SERVER_PATHS: [&str; 2] = [
    "node_modules/diagnostic-languageserver/bin/index.js",
    "node_modules/diagnostic-languageserver/bin/diagnostic-languageserver",
];
const PACKAGE_NAME: &str = "diagnostic-languageserver";

#[derive(Default)]
struct SwiftLintUserSettings {
    strict: bool,
    additional_parameters: Vec<String>,
}

struct SwiftLintExtension {
    did_find_server: bool,
}

impl SwiftLintExtension {
    fn server_exists(&self) -> bool {
        self.resolved_server_path().is_some()
    }

    fn resolved_server_path(&self) -> Option<String> {
        for path in SERVER_PATHS {
            if fs::metadata(path).is_ok_and(|stat| stat.is_file()) {
                return Some(path.to_string());
            }
        }
        None
    }

    fn server_script_path(&mut self, language_server_id: &LanguageServerId) -> Result<String> {
        let server_exists = self.server_exists();
        if self.did_find_server && server_exists {
            return self
                .resolved_server_path()
                .ok_or_else(|| "server path disappeared unexpectedly".to_string().into());
        }

        zed::set_language_server_installation_status(
            language_server_id,
            &zed::LanguageServerInstallationStatus::CheckingForUpdate,
        );

        let version = zed::npm_package_latest_version(PACKAGE_NAME)?;
        if !server_exists
            || zed::npm_package_installed_version(PACKAGE_NAME)?.as_ref() != Some(&version)
        {
            zed::set_language_server_installation_status(
                language_server_id,
                &zed::LanguageServerInstallationStatus::Downloading,
            );
            let result = zed::npm_install_package(PACKAGE_NAME, &version);
            match result {
                Ok(()) => {
                    if !self.server_exists() {
                        Err(format!(
                            "installed package '{PACKAGE_NAME}' did not contain expected paths: {}",
                            SERVER_PATHS.join(", ")
                        ))?;
                    }
                }
                Err(error) => {
                    if !self.server_exists() {
                        Err(error)?;
                    }
                }
            }
        }

        self.did_find_server = true;
        self.resolved_server_path().ok_or_else(|| {
            format!(
                "installed package '{PACKAGE_NAME}' but no known executable entry was found"
            )
            .into()
        })
    }

    fn default_initialization_options() -> serde_json::Value {
        let settings = SwiftLintUserSettings::default();
        Self::default_initialization_options_with_settings(&settings)
    }

    fn default_initialization_options_with_settings(
        settings: &SwiftLintUserSettings,
    ) -> serde_json::Value {
        let mut args = vec!["lint".to_string(), "--quiet".to_string()];
        if settings.strict {
            args.push("--strict".to_string());
        }
        args.extend(settings.additional_parameters.clone());
        args.push("--reporter".to_string());
        args.push("json".to_string());
        args.push("%filepath".to_string());

        serde_json::json!({
            "linters": {
                "swiftlint": {
                    "command": "swiftlint",
                    "debounce": 100,
                    "sourceName": "swiftlint",
                    "args": args,
                    "parseJson": {
                        "sourceName": "file",
                        "sourceNameFilter": true,
                        "line": "line",
                        "column": "character",
                        "security": "severity",
                        "message": "${reason} (${rule_id})"
                    },
                    "securities": {
                        "Error": "error",
                        "Warning": "warning"
                    }
                }
            },
            "filetypes": {
                "swift": "swiftlint"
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
        Self {
            did_find_server: false,
        }
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        _worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let server_path = self.server_script_path(language_server_id)?;

        Ok(zed::Command {
            command: zed::node_binary_path()?,
            args: vec![
                env::current_dir()
                    .map_err(|err| format!("failed to resolve current directory: {err}"))?
                    .join(server_path)
                    .to_string_lossy()
                    .to_string(),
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
}

zed::register_extension!(SwiftLintExtension);
