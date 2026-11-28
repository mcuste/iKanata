use std::path::Path;
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, ensure};
use clap::CommandFactory;
use ikanata_native::Operation;

use crate::args::{Cli, Commands};

pub(super) fn run(command: Option<Commands>, verbose: bool) -> Result<ExitCode> {
    let Some(command) = command else {
        Cli::command().print_help()?;
        println!();
        return Ok(ExitCode::SUCCESS);
    };
    tracing::debug!(?command, "executing CLI command");
    let operation = match command {
        Commands::Setup {
            install_driver,
            enable_startup,
        } => {
            let arguments = [
                Some("setup"),
                install_driver.then_some("--install-driver"),
                enable_startup.then_some("--enable-startup"),
            ];
            return app_command(arguments.into_iter().flatten(), verbose);
        }
        Commands::Uninstall {
            keep_app,
            remove_driver,
            remove_config,
        } => {
            let arguments = [
                Some("uninstall"),
                keep_app.then_some("--keep-app"),
                remove_driver.then_some("--remove-driver"),
                remove_config.then_some("--remove-config"),
            ];
            return app_command(arguments.into_iter().flatten(), verbose);
        }
        Commands::Status => Operation::Status,
        Commands::Start => Operation::Start,
        Commands::Stop => Operation::Stop,
        Commands::Reload => Operation::Reload,
        Commands::Logs => Operation::Logs,
    };
    service_command(operation)?;
    Ok(ExitCode::SUCCESS)
}

fn app_command(
    arguments: impl IntoIterator<Item = &'static str>,
    verbose: bool,
) -> Result<ExitCode> {
    let executable = Path::new("/Applications/iKanata.app/Contents/MacOS/ikanata-app");
    ensure!(
        executable.is_file(),
        "iKanata is not installed. Install the local package before running setup"
    );
    let mut command = Command::new(executable);
    command.args(arguments);
    if verbose {
        command.arg("--verbose");
    }
    let status = command
        .status()
        .context("Cannot open the installed iKanata application")?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn service_command(operation: Operation) -> Result<()> {
    if matches!(operation, Operation::Reload | Operation::Start) {
        let engine =
            ikanata_native::bundle_resource("kanata").context("The installed engine is missing")?;
        ikanata_native::verify_executable(&engine, "io.github.mcuste.ikanata.engine")
            .context("The installed engine signature is invalid")?;
        let home = ikanata_native::home_for_uid(ikanata_native::effective_uid())?;
        ikanata_config::validate(&engine, &ikanata_config::default_path(&home))
            .context("Cannot load your configuration. The active keymap remains unchanged")?;
    }
    tracing::debug!(?operation, "requesting native service operation");
    let reply = ikanata_diagnostics::with_spinner("Waiting for the iKanata service", || {
        ikanata_native::request(operation)
    })
    .context("Cannot contact the approved iKanata service. Run ikanata setup and check Login Items & Extensions")?;
    let mut lines = reply.lines().skip(1);
    let state = lines
        .next()
        .unwrap_or("state=unknown")
        .trim_start_matches("state=")
        .replace('_', " ");
    let approval_required = operation == Operation::Status && state == "permissions missing";
    let detail = if approval_required {
        required_approvals(lines)
    } else {
        lines
            .filter_map(|line| {
                if operation != Operation::Status {
                    return Some(line);
                }
                match line {
                    "accessibility=granted" | "input_monitoring=granted" => None,
                    "engine_exited=true" => {
                        Some("The remapping engine exited. Run ikanata logs for details.")
                    }
                    _ => Some(line),
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    ensure!(ikanata_core::succeeded(&reply), "{state}: {detail}");
    if operation == Operation::Logs {
        println!("{detail}");
    } else {
        let message = if approval_required {
            format!(
                "iKanata: approval required\n{detail}\n\
                 Run `ikanata setup` to open System Settings. If iKanata is already on but \
                 approval is still required, select it and click −. If iKanata is not listed, \
                 click +, select /Applications/iKanata.app, and turn it on."
            )
        } else {
            format!("iKanata: {state}\n{detail}")
        };
        if operation != Operation::Status || state == "running" {
            cliclack::log::success(message)?;
        } else if matches!(state.as_str(), "stopped" | "paused") {
            cliclack::log::info(message)?;
        } else {
            cliclack::log::warning(message)?;
        }
    }
    Ok(())
}

fn required_approvals<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines
        .filter_map(|line| match line {
            "accessibility=missing" => Some("- Accessibility"),
            "input_monitoring=missing" => Some("- Input Monitoring"),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::required_approvals;

    #[test]
    fn lists_only_approvals_that_still_need_action() {
        assert_eq!(
            required_approvals(
                [
                    "Approve iKanata in Accessibility and Input Monitoring.",
                    "accessibility=granted",
                    "input_monitoring=missing",
                ]
                .into_iter()
            ),
            "- Input Monitoring"
        );
        assert_eq!(
            required_approvals(["accessibility=missing", "input_monitoring=missing"].into_iter()),
            "- Accessibility\n- Input Monitoring"
        );
    }
}
