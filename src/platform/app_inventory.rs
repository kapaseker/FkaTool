use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Seek};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui_kit::gpui::{Image, ImageFormat};

use crate::device::{AppIcon, AppInventoryReporter, AppInventoryUpdate, InstalledApp};
use crate::resource::text::{self, DeviceText};

use super::new_command;

const JAR: &[u8] = include_bytes!("../../device-helper/app-inventory.jar");

/// adb 命令最长等待时间：设备端命令挂死时到点强杀，保证调用方一定能返回、UI 不会被永久锁死。
const PM_TIMEOUT: Duration = Duration::from_secs(20);

/// 带超时地执行命令并收集输出。`pm clear`/`uninstall` 输出极小，轮询 try_wait 不会因管道写满而死锁。
fn output_with_timeout(command: &mut Command, timeout: Duration) -> Result<std::process::Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("starting adb command")?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().context("waiting for adb command")? {
            Some(_) => return child.wait_with_output().context("reading adb output"),
            None => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait_with_output();
                    bail!("adb command timed out after {}s", timeout.as_secs());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

pub fn list_installed_apps(serial: &str, mut report: AppInventoryReporter) -> Result<()> {
    let result = (|| {
        let (user, apps) = read_package_list(serial)?;
        let empty = apps.is_empty();
        ensure!(
            report(AppInventoryUpdate::Packages { user, apps }),
            "app inventory cancelled"
        );
        if empty {
            return Ok(());
        }
        run_helper(serial, "list", Some(user), &[], |stream| {
            read_app_names(stream, &mut *report)
        })
    })();
    if let Err(error) = &result {
        log::debug!("device: app inventory: {error:#}");
    }
    result.context(text::text(DeviceText::AppsReadFailed))
}

fn read_package_list(serial: &str) -> Result<(u32, Vec<InstalledApp>)> {
    let output = new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "-T",
            r#"user=$(am get-current-user) && printf '%s\n' "$user" && echo '#S' && pm list packages -s --user "$user" && echo '#A' && pm list packages --user "$user""#,
        ])
        .output()
        .context("starting Android package list query")?;
    ensure!(
        output.status.success(),
        "pm list packages: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    parse_package_list(std::str::from_utf8(&output.stdout)?)
}

fn parse_package_list(output: &str) -> Result<(u32, Vec<InstalledApp>)> {
    let mut lines = output.lines().map(str::trim);
    let user = lines.next().context("missing Android user")?.parse()?;
    ensure!(lines.next() == Some("#S"), "missing system package marker");
    let mut system = HashSet::new();
    for line in lines.by_ref() {
        if line == "#A" {
            break;
        }
        if line.is_empty() {
            continue;
        }
        let package = line
            .strip_prefix("package:")
            .context("invalid system package entry")?;
        ensure!(package_token(package), "invalid package name");
        system.insert(package.to_owned());
    }
    let mut packages = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let package = line
            .strip_prefix("package:")
            .context("invalid package list entry")?;
        ensure!(package_token(package), "invalid package name");
        packages.push(package.to_owned());
    }
    packages.sort_unstable();
    packages.dedup();
    let apps = packages
        .into_iter()
        .map(|package| InstalledApp {
            system: system.contains(&package),
            name: None,
            package,
        })
        .collect();
    Ok((user, apps))
}

fn read_app_names(
    stream: &mut dyn BufRead,
    report: &mut dyn FnMut(AppInventoryUpdate) -> bool,
) -> Result<()> {
    let frame = read_frame(stream)?;
    let (count, mut data) = response(&frame)?;
    let mut packages = Vec::with_capacity(count);
    for _ in 0..count {
        let package = std::str::from_utf8(field(&mut data, 512)?)?;
        ensure!(package_token(package), "invalid package name");
        packages.push(package.to_owned());
    }
    ensure!(data.is_empty(), "unexpected package data");
    let mut start = 0;
    while start < count {
        let frame = read_frame(stream)?;
        let (batch, mut data) = response(&frame)?;
        ensure!(batch > 0 && batch <= count - start, "invalid name batch");
        let mut names = Vec::with_capacity(batch);
        for package in &packages[start..start + batch] {
            let name = std::str::from_utf8(field(&mut data, 1024 * 1024)?)?;
            names.push((package.clone(), name.to_owned()));
        }
        ensure!(data.is_empty(), "unexpected app name data");
        ensure!(
            report(AppInventoryUpdate::Names(names)),
            "app inventory cancelled"
        );
        start += batch;
    }
    Ok(())
}

pub fn read_app_icons(serial: &str, packages: &[String]) -> Result<Vec<Option<AppIcon>>> {
    run_helper(serial, "icons", None, packages, |stream| {
        let frame = read_frame(stream)?;
        let (count, mut data) = response(&frame)?;
        ensure!(count == packages.len(), "unexpected icon count");
        let mut icons = Vec::with_capacity(count);
        for _ in 0..count {
            let bytes = field(&mut data, 64 * 1024)?;
            icons.push(
                bytes
                    .starts_with(b"\x89PNG\r\n\x1a\n")
                    .then(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))),
            );
        }
        ensure!(data.is_empty(), "unexpected app icon data");
        Ok(icons)
    })
}

fn package_token(package: &str) -> bool {
    !package.is_empty()
        && package
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
}

/// 执行 `pm` 操作命令：设备打印 `Success` 视为成功，否则回传设备输出作为失败原因。
fn run_pm(serial: &str, package: &str, args: &[&str]) -> Result<(), String> {
    if !package_token(package) {
        return Err("invalid package name".to_string());
    }
    let output = output_with_timeout(
        new_command("adb").args(["-s", serial, "shell"]).args(args),
        PM_TIMEOUT,
    )
    .map_err(|err| err.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr).trim().to_string()
    } else {
        stdout
    };
    if output.status.success() && message.contains("Success") {
        Ok(())
    } else {
        Err(if message.is_empty() {
            output.status.to_string()
        } else {
            message
        })
    }
}

pub fn clear_app_data(serial: &str, package: &str, user: u32) -> Result<(), String> {
    let user = user.to_string();
    run_pm(serial, package, &["pm", "clear", "--user", &user, package])
}

pub fn uninstall_app(serial: &str, package: &str, user: u32) -> Result<(), String> {
    let user = user.to_string();
    run_pm(
        serial,
        package,
        &["pm", "uninstall", "--user", &user, package],
    )
}

fn run_helper<T>(
    serial: &str,
    mode: &str,
    user: Option<u32>,
    packages: &[String],
    read: impl FnOnce(&mut dyn BufRead) -> Result<T>,
) -> Result<T> {
    ensure!(
        packages.iter().all(|package| package_token(package)),
        "invalid package name"
    );
    let temp = tempfile::Builder::new().prefix("fka-apps-").tempdir()?;
    let mut stderr = tempfile::tempfile()?;
    let stderr_output = stderr.try_clone()?;
    let jar = temp.path().join("app-inventory.jar");
    std::fs::write(&jar, JAR)?;
    let unique = temp
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .context("invalid temporary directory")?;
    let remote = format!("/data/local/tmp/{unique}.jar");

    let push = new_command("adb")
        .args(["-s", serial, "push"])
        .arg(&jar)
        .arg(&remote)
        .output()
        .context("starting adb push")?;
    if !push.status.success() {
        remove_helper(serial, &remote);
        bail!("adb push: {}", String::from_utf8_lossy(&push.stderr).trim());
    }

    // Android 14+ may reject writable DEX. The trap removes the JAR when the command ends.
    let user = user.map_or_else(|| "\"$(am get-current-user)\"".into(), |id| id.to_string());
    let command = format!(
        "trap 'rm -f {remote}' EXIT; chmod 400 {remote} && CLASSPATH={remote} app_process / fkatool.AppInventory {mode} {user} {}",
        packages.join(" "),
    );
    let child = new_command("adb")
        .args(["-s", serial, "shell", "-T", &command])
        .stdout(Stdio::piped())
        .stderr(Stdio::from(stderr_output))
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            remove_helper(serial, &remote);
            return Err(error).context("starting adb shell");
        }
    };
    let mut stream = BufReader::new(child.stdout.take().unwrap());
    let result = read(&mut stream).and_then(|value| {
        ensure!(
            stream.fill_buf()?.is_empty(),
            "unexpected app inventory output"
        );
        Ok(value)
    });
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait();
    if result.is_err() || !status.as_ref().is_ok_and(|status| status.success()) {
        remove_helper(serial, &remote);
    }
    let status = status?;
    if !status.success() {
        stderr.rewind()?;
        let mut diagnostic = Vec::new();
        stderr.take(32 * 1024).read_to_end(&mut diagnostic)?;
        let diagnostic = String::from_utf8_lossy(&diagnostic);
        let message = format!("app_process {status}: {}", diagnostic.trim());
        return match result {
            Err(error) => Err(error.context(message)),
            Ok(_) => Err(anyhow::anyhow!(message)),
        };
    }
    result
}

fn read_frame(stream: &mut dyn BufRead) -> Result<Vec<u8>> {
    // Windows adb shell can translate LF to CRLF even without a PTY.
    let mut encoded = String::new();
    stream.take(24 * 1024 * 1024).read_line(&mut encoded)?;
    ensure!(encoded.ends_with('\n'), "truncated app inventory frame");
    STANDARD
        .decode(encoded.trim())
        .context("invalid app inventory encoding")
}

fn remove_helper(serial: &str, remote: &str) {
    let _ = new_command("adb")
        .args(["-s", serial, "shell", "rm", "-f", remote])
        .output();
}

fn response(output: &[u8]) -> Result<(usize, &[u8])> {
    let mut data = output
        .strip_prefix(b"FKA1")
        .context("invalid app inventory header")?;
    let count = read_u32(&mut data)?;
    ensure!(count <= 65_536, "excessive app inventory count");
    Ok((count, data))
}

fn read_u32(data: &mut &[u8]) -> Result<usize> {
    let mut bytes = [0; 4];
    data.read_exact(&mut bytes)?;
    Ok(u32::from_be_bytes(bytes) as usize)
}

fn field<'a>(data: &mut &'a [u8], max: usize) -> Result<&'a [u8]> {
    let size = read_u32(data)?;
    ensure!(size <= max, "oversized app inventory field");
    let (value, remaining) = data
        .split_at_checked(size)
        .context("truncated app inventory field")?;
    *data = remaining;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_frames_preserve_unicode_and_reject_truncated_fields() {
        let (count, mut data) =
            response(b"FKA1\0\0\0\x01\0\0\0\x03\xe8\xae\xbe\0\0\0\x02x").unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            std::str::from_utf8(field(&mut data, 32).unwrap()).unwrap(),
            "设"
        );
        assert!(field(&mut data, 32).is_err());
        assert!(package_token("android"));
        assert!(!package_token("app;id"));
    }

    #[test]
    fn system_package_list_preserves_user_and_sorts_packages() {
        let (user, apps) = parse_package_list(
            "10\r\n#S\r\npackage:android\r\n#A\r\npackage:com.example\r\npackage:android\r\n",
        )
        .unwrap();
        assert_eq!(user, 10);
        assert_eq!(apps[0].package, "android");
        assert!(apps[0].system);
        assert_eq!(apps[1].package, "com.example");
        assert!(!apps[1].system);
        assert!(parse_package_list("0\nError: unknown user\n").is_err());
    }

    #[test]
    fn inventory_matches_names_to_the_helper_package_order() {
        let frame = |text: &[u8]| {
            let mut bytes = b"FKA1\0\0\0\x01".to_vec();
            bytes.extend((text.len() as u32).to_be_bytes());
            bytes.extend(text);
            STANDARD.encode(bytes)
        };
        let packages = frame(b"android");
        let names = frame("系统".as_bytes());
        let wire = format!("{packages}\r\n{names}\r\n");
        let mut received = Vec::new();
        read_app_names(&mut wire.as_bytes(), &mut |event| {
            received.push(event);
            true
        })
        .unwrap();
        assert_eq!(received.len(), 1);
        assert!(matches!(&received[0], AppInventoryUpdate::Names(names)
            if names == &[("android".into(), "系统".into())]));
        assert!(read_app_names(&mut packages.as_bytes(), &mut |_| true).is_err());
    }

    #[test]
    #[ignore = "requires FKA_TEST_DEVICE and a connected Android device"]
    fn device_inventory_returns_names_and_icons_without_pulling_apks() {
        let serial = std::env::var("FKA_TEST_DEVICE").expect("FKA_TEST_DEVICE");
        let start = std::time::Instant::now();
        let (send, receive) = std::sync::mpsc::channel();
        list_installed_apps(
            &serial,
            Box::new(move |update| send.send((start.elapsed(), update)).is_ok()),
        )
        .unwrap();
        let elapsed = start.elapsed();
        let mut events = receive.into_iter();
        let (package_time, AppInventoryUpdate::Packages { apps, .. }) = events.next().unwrap()
        else {
            panic!("first frame must list the packages");
        };
        let packages: Vec<String> = apps.into_iter().map(|app| app.package).collect();
        let mut names = std::collections::HashMap::new();
        let mut batches = 0;
        let mut first_names = None;
        for (time, event) in events {
            let AppInventoryUpdate::Names(batch) = event else {
                panic!("expected a name batch");
            };
            first_names.get_or_insert(time);
            names.extend(batch);
            batches += 1;
        }
        assert_eq!(names.len(), packages.len());
        assert!(batches > 1 || packages.len() <= 16);
        let baseline = new_command("adb")
            .args([
                "-s",
                &serial,
                "shell",
                "-T",
                "pm list packages --user \"$(am get-current-user)\"",
            ])
            .output()
            .unwrap();
        assert!(baseline.status.success());
        let mut expected = std::str::from_utf8(&baseline.stdout)
            .unwrap()
            .lines()
            .map(|line| line.trim().strip_prefix("package:").unwrap())
            .collect::<Vec<_>>();
        expected.sort_unstable();
        assert_eq!(packages, expected);
        let settings = "com.android.settings";
        assert!(!names[settings].trim().is_empty());
        assert_ne!(names[settings], settings);
        eprintln!(
            "{} packages in {:?}, first names in {:?}, all names in {:?} across {batches} batches",
            packages.len(),
            package_time,
            first_names.unwrap(),
            elapsed
        );
        let start = std::time::Instant::now();
        let batch = std::iter::once(settings.to_owned())
            .chain(packages.into_iter().take(47))
            .collect::<Vec<_>>();
        let icons = read_app_icons(&serial, &batch).unwrap();
        assert!(icons[0].is_some());
        eprintln!(
            "{} of {} icons in {:?}",
            icons.iter().flatten().count(),
            batch.len(),
            start.elapsed()
        );
    }
}
