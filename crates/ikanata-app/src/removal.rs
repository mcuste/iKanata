use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use ikanata_native::Operation;
use ikanata_service::{VirtualHidRemovalState, virtual_hid_removal_state};

use crate::setup;

const MANAGER: &str = "/Applications/.Karabiner-VirtualHIDDevice-Manager.app/Contents/MacOS/Karabiner-VirtualHIDDevice-Manager";
const RUNTIME: &str = "/Library/Application Support/iKanata";
const EXECUTABLES: &str = "/Library/PrivilegedHelperTools/iKanata";

#[derive(Clone, Copy)]
enum DriverRemoval {
    Unchanged,
    Removed,
    PendingRestart,
}

pub(super) fn run(keep_app: bool, remove_driver: bool, remove_config: bool) -> Result<()> {
    let uid = ikanata_native::effective_uid();
    ensure!(uid != 0, "Run uninstall as your normal login user");
    let home = ikanata_native::home_for_uid(uid)?;
    let cache = home.join("Library/Caches/io.github.mcuste.ikanata");
    let _observer_lock =
        ikanata_diagnostics::with_spinner("Stopping the iKanata background app", || {
            stop_observer(&cache, uid)
        })?;
    ikanata_diagnostics::with_spinner("Removing the iKanata login item", || {
        ikanata_native::set_login_enabled(false)
    })
    .context("Cannot remove login registration")?;
    let driver = if path_absent(RUNTIME)? {
        ensure!(
            path_absent(EXECUTABLES)?,
            "The protected installation is incomplete; reinstall iKanata before retrying uninstall"
        );
        if remove_driver {
            let extension = virtual_hid_removal_state().context("Cannot inspect VirtualHID")?;
            ensure!(
                extension != VirtualHidRemovalState::Registered
                    && path_absent("/Applications/.Karabiner-VirtualHIDDevice-Manager.app")?
                    && path_absent(
                        "/Library/Application Support/org.pqrs/Karabiner-DriverKit-VirtualHIDDevice"
                    )?,
                "VirtualHID still exists. Reinstall iKanata before requesting driver removal"
            );
            if extension == VirtualHidRemovalState::PendingRestart {
                DriverRemoval::PendingRestart
            } else {
                DriverRemoval::Unchanged
            }
        } else {
            DriverRemoval::Unchanged
        }
    } else {
        remove_runtime(uid, remove_driver)?
    };
    if remove_config {
        remove_configuration(&home)?;
    }
    if cache.try_exists()? {
        fs::remove_dir_all(&cache).context("Cannot remove the application cache")?;
    }
    ikanata_diagnostics::with_spinner(
        "Unregistering the iKanata service",
        ikanata_native::unregister_service,
    )
    .context("Cannot unregister the privileged service")?;
    if !keep_app {
        remove_app()?;
    }
    report_removed(keep_app, driver, remove_config)
}

fn report_removed(keep_app: bool, driver: DriverRemoval, remove_config: bool) -> Result<()> {
    let app = if keep_app {
        "iKanata services removed. The app remains for the package manager to remove."
    } else {
        "iKanata services and app removed."
    };
    let driver_detail = match driver {
        DriverRemoval::Unchanged => "",
        DriverRemoval::Removed => " VirtualHID driver removed.",
        DriverRemoval::PendingRestart => " VirtualHID package files removed.",
    };
    let config = if remove_config {
        "config.kbd removed; other configuration files remain unchanged."
    } else {
        "Your keymaps remain unchanged."
    };
    cliclack::log::success(format_args!("{app}{driver_detail} {config}"))?;
    if matches!(driver, DriverRemoval::PendingRestart) {
        cliclack::log::warning(
            "Restart macOS to finish unloading VirtualHID. You do not need to run uninstall again.",
        )?;
    }
    Ok(())
}

fn remove_runtime(uid: u32, remove_driver: bool) -> Result<DriverRemoval> {
    let status = ikanata_diagnostics::with_spinner(
        "Checking iKanata service registration",
        ikanata_native::service_status,
    )
    .context("Cannot inspect service registration")?;
    if status != "enabled" {
        ikanata_diagnostics::with_spinner(
            "Registering the iKanata service",
            ikanata_native::register_service,
        )
        .context("Approve the service to remove its protected runtime files")?;
    }
    if let Err(error) = request(Operation::Stop) {
        return Err(match error.downcast_ref::<io::Error>().map(io::Error::kind) {
            Some(io::ErrorKind::TimedOut | io::ErrorKind::ConnectionRefused) => error.context(
                "The iKanata service did not respond. If you just installed or updated iKanata, restart the Mac without reinstalling, then retry uninstall",
            ),
            _ => error.context("Cannot stop remapping before uninstall"),
        });
    }
    let runtime = request(Operation::Status).context("Cannot inspect runtime enrollment")?;
    if runtime.lines().nth(1) == Some("state=setup_required") {
        request(Operation::Setup).context("Cannot enroll the login user for protected cleanup")?;
    }
    let ownership =
        request(Operation::DriverOwnership).context("Cannot inspect driver ownership")?;
    let owned = match ownership.lines().nth(2) {
        Some("driver_owned=true") => true,
        Some("driver_owned=false") => false,
        _ => bail!("The service returned an invalid driver ownership response"),
    };
    let driver = if remove_driver || owned {
        request(Operation::PrepareDriverRemoval)
            .context("Cannot stop driver consumers before deactivation")?;
        deactivate_driver(uid)?;
        let reply = request(Operation::RemoveDriver).context(
            "Driver cleanup did not finish. iKanata remains installed; use --verbose for details before retrying uninstall",
        )?;
        match reply.lines().nth(2) {
            Some("driver_restart_required=true") => DriverRemoval::PendingRestart,
            Some("driver_restart_required=false") => DriverRemoval::Removed,
            _ => bail!("The service returned an invalid VirtualHID removal response"),
        }
    } else {
        DriverRemoval::Unchanged
    };
    reset_privacy_permissions()?;
    request(Operation::Uninstall).context("Cannot stop and remove the owned runtime")?;
    Ok(driver)
}

fn path_absent(path: &str) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
}

fn remove_app() -> Result<()> {
    cliclack::log::info("Authorize removal of iKanata.app in the macOS administrator prompt.")?;
    let status = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "do shell script (item 1 of argv) with administrator privileges",
            "-e",
            "end run",
            include_str!("remove-app.sh"),
        ])
        .stdin(Stdio::null())
        .status()
        .context("Cannot open the macOS administrator prompt")?;
    ensure!(
        status.success(),
        "Could not finish app removal. Run ikanata uninstall again with the same options"
    );
    Ok(())
}

fn request(operation: Operation) -> Result<String> {
    let reply = ikanata_diagnostics::with_spinner("Waiting for the iKanata service", || {
        ikanata_native::request(operation)
    })
    .context("Cannot contact the approved iKanata service")?;
    ensure!(
        ikanata_core::succeeded(&reply),
        "{}",
        setup::service_detail(&reply)
    );
    Ok(reply)
}

fn stop_observer(cache: &Path, uid: u32) -> Result<Option<File>> {
    if !cache.try_exists()? {
        return Ok(None);
    }
    let metadata = fs::symlink_metadata(cache)?;
    ensure!(
        metadata.is_dir() && metadata.uid() == uid && metadata.mode() & 0o7777 == 0o700,
        "Cannot remove an unsafe application cache"
    );
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(0x100)
        .open(cache.join("observer.stop"))?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(0x100)
        .open(cache.join("app.lock"))?;
    let deadline = Instant::now() + Duration::from_secs(75);
    loop {
        match ikanata_native::lock_file(&lock) {
            Ok(()) => return Ok(Some(lock)),
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                bail!(
                    "The iKanata background app did not stop within 75 seconds. Retry uninstall after the background app exits"
                );
            }
            Err(error) => return Err(error).context("Cannot stop background observation"),
        }
    }
}

fn deactivate_driver(uid: u32) -> Result<()> {
    if virtual_hid_removal_state().context("Cannot inspect VirtualHID")?
        != VirtualHidRemovalState::Registered
    {
        return Ok(());
    }
    ensure!(
        ikanata_native::console_uid()? == uid && ikanata_native::session_active(uid)?,
        "Remove VirtualHID from your active, unlocked login session"
    );
    ikanata_native::verify_driver_manager().context("The driver manager signature is invalid")?;
    cliclack::log::info("Approve VirtualHID deactivation if macOS prompts you.")?;
    let output =
        ikanata_diagnostics::with_spinner("Waiting for macOS to deactivate VirtualHID", || {
            Command::new(MANAGER)
                .arg("deactivate")
                .env_clear()
                .stdin(Stdio::null())
                .output()
        })
        .context("Cannot run the signed driver manager; no driver files were removed")?;
    if !output.status.success() {
        let detail = if output.stderr.is_empty() {
            &output.stdout
        } else {
            &output.stderr
        };
        bail!(
            "VirtualHID deactivation failed ({}): {}",
            output.status,
            String::from_utf8_lossy(detail).trim()
        );
    }
    ensure!(
        virtual_hid_removal_state().context("Cannot confirm VirtualHID deactivation")?
            != VirtualHidRemovalState::Registered,
        "macOS has not scheduled VirtualHID removal. Complete the macOS approval prompt, then retry the same uninstall command"
    );
    Ok(())
}

fn remove_configuration(home: &Path) -> Result<()> {
    let path = ikanata_config::default_path(home);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("Cannot remove config.kbd"),
    }
    if let Some(directory) = path.parent() {
        match fs::symlink_metadata(directory) {
            Ok(metadata) if !metadata.is_dir() => return Ok(()),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                return Err(error).context("Cannot inspect the configuration directory");
            }
        }
        match fs::remove_dir(directory) {
            Ok(()) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                ) => {}
            Err(error) => {
                return Err(error).context("Cannot remove the empty configuration directory");
            }
        }
    }
    Ok(())
}

fn reset_privacy_permissions() -> Result<()> {
    for service in ["Accessibility", "ListenEvent"] {
        let status = Command::new("/usr/bin/tccutil")
            .args(["reset", service, "io.github.mcuste.ikanata"])
            .env_clear()
            .stdin(Stdio::null())
            .status()
            .with_context(|| format!("Cannot reset iKanata's {service} permission"))?;
        ensure!(
            status.success(),
            "macOS could not reset iKanata's {service} permission ({status}). iKanata remains installed; review its privacy permissions in System Settings before retrying uninstall"
        );
    }
    Ok(())
}
