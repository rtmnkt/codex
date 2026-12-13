//! Cloud selection for commands that open threads. Validate after merging command scopes.

use crate::CliConfigOverrides;
use crate::SharedCliOptions;
use clap::Args;

#[derive(Args, Clone, Debug, Default)]
pub struct CloudOptions {
    /// Open the session on Codex Cloud.
    #[arg(id = "cloud", long = "cloud")]
    pub enabled: bool,

    /// Use this saved Cloud environment when starting a thread with --cloud.
    #[arg(id = "cloud_env", long = "env", value_name = "ENV_ID")]
    pub environment: Option<String>,
}

impl CloudOptions {
    pub fn inherit(&mut self, root: Self) {
        self.enabled |= root.enabled;
        if self.environment.is_none() {
            self.environment = root.environment;
        }
    }

    /// Reject explicit execution settings that the native Cloud backend cannot enforce.
    pub fn validate(
        &self,
        options: &SharedCliOptions,
        overrides: &CliConfigOverrides,
        resuming: bool,
    ) -> Result<(), String> {
        self.validate_options(options, overrides, resuming, false)
    }

    /// Only a new exec thread can send explicit Cloud launch settings.
    pub fn validate_exec(
        &self,
        options: &SharedCliOptions,
        overrides: &CliConfigOverrides,
        resuming: bool,
    ) -> Result<(), String> {
        self.validate_options(options, overrides, resuming, !resuming)
    }

    fn validate_options(
        &self,
        options: &SharedCliOptions,
        overrides: &CliConfigOverrides,
        resuming: bool,
        allow_launch_settings: bool,
    ) -> Result<(), String> {
        if !self.enabled {
            return if self.environment.is_some() {
                Err("--env requires --cloud".into())
            } else {
                Ok(())
            };
        }
        if options.oss
            || options.oss_provider.is_some()
            || options.config_profile_v2.is_some()
            || (options.sandbox_mode.is_some() && !allow_launch_settings)
            || options.auto_review
            || options.dangerously_bypass_approvals_and_sandbox
            || options.bypass_hook_trust
            || options.worktree
            || !options.add_dir.is_empty()
        {
            return Err(
                "--cloud cannot apply local provider, profile, permission, or worktree options"
                    .into(),
            );
        }
        if self
            .environment
            .as_ref()
            .is_some_and(|id| id.trim().is_empty())
        {
            return Err("--env requires a saved environment ID".into());
        }
        let overrides = overrides.parse_overrides()?;
        if resuming
            && (self.environment.is_some()
                || options.model.is_some()
                || overrides.iter().any(|(key, _)| key == "model"))
        {
            return Err("Cloud resume uses the thread's saved environment and model".into());
        }
        for (key, _) in overrides {
            match key.as_str() {
                "model_reasoning_effort" if allow_launch_settings => {}
                "model"
                | "forced_login_method"
                | "forced_chatgpt_workspace_id"
                | "cli_auth_credentials_store"
                | "features.tui_multi_backend" => {}
                key if key.starts_with("tui.") => {}
                _ => {
                    return Err(format!(
                        "--cloud cannot enforce the local config override {key}"
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SandboxModeCliArg;

    #[test]
    fn launch_settings_are_only_allowed_for_new_cloud_exec_threads() {
        let cloud = CloudOptions {
            enabled: true,
            environment: None,
        };
        let options = SharedCliOptions {
            sandbox_mode: Some(SandboxModeCliArg::WorkspaceWrite),
            ..Default::default()
        };
        let effort = CliConfigOverrides {
            raw_overrides: vec!["model_reasoning_effort=high".into()],
        };
        assert!(cloud.validate_exec(&options, &effort, false).is_ok());
        assert!(
            cloud
                .validate_exec(&options, &CliConfigOverrides::default(), true)
                .is_err()
        );
        assert!(
            cloud
                .validate_exec(&SharedCliOptions::default(), &effort, true)
                .is_err()
        );
        assert!(cloud.validate(&options, &effort, false).is_err());
        let other = CliConfigOverrides {
            raw_overrides: vec!["sandbox_mode=read-only".into()],
        };
        assert!(cloud.validate_exec(&options, &other, false).is_err());
    }
}
