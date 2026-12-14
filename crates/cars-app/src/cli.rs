// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/Commands.kt).
#![allow(dead_code)]

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use cars_platform::PairedDevice;
use cars_usb::UsbDeviceInfo;
use clap::{Parser, Subcommand};

use crate::config::{self, Transport};
use crate::logging::LogLevel;

pub(crate) const APPLE_VENDOR_ID: u16 = 0x05ac;
const MAJOR_CLASS_PHONE: u32 = 2;

#[derive(Debug, Parser)]
#[command(name = "cars", about = "A desktop CarPlay receiver", disable_version_flag = true)]
pub(crate) struct Cli {
    /// Show a test picture in the window without an iPhone.
    #[arg(long, global = true)]
    pub(crate) demo: bool,

    /// How the iPhone connects, over the config file's transport.
    #[arg(long, value_enum, global = true)]
    pub(crate) transport: Option<Transport>,

    /// The config file; its folder also holds the keys, pairings and logs.
    #[arg(long, value_name = "FILE", global = true)]
    pub(crate) config: Option<PathBuf>,

    /// How much the log tells; without it, RUST_LOG or info.
    #[arg(long, value_enum, value_name = "LEVEL", global = true)]
    pub(crate) log_level: Option<LogLevel>,

    /// Print the version and the attributions.
    #[arg(short = 'V', long)]
    pub(crate) version: bool,

    #[command(subcommand)]
    pub(crate) command: Option<Command>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Subcommand)]
pub(crate) enum Command {
    /// Run the receiver (the default).
    Run,
    /// List the iPhones on USB, the phones paired over Bluetooth, and the audio devices.
    Devices,
}

impl Cli {
    pub(crate) fn command_or_run(&self) -> Command {
        self.command.unwrap_or(Command::Run)
    }

    pub(crate) fn config_path(&self) -> anyhow::Result<PathBuf> {
        match &self.config {
            Some(path) => Ok(path.clone()),
            None => config::default_config_dir()
                .map(|dir| dir.join(config::CONFIG_FILE))
                .ok_or_else(|| anyhow::anyhow!("this system has no config folder; pass --config <FILE>")),
        }
    }

    pub(crate) fn config_dir(&self) -> anyhow::Result<PathBuf> {
        let path = self.config_path()?;
        Ok(match path.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir.to_owned(),
            _ => Path::new(".").to_owned(),
        })
    }

    pub(crate) fn transport_or(&self, configured: Transport) -> Transport {
        self.transport.unwrap_or(configured)
    }
}

pub(crate) fn version_text() -> String {
    let mut text = format!("cars {}\n", env!("CARGO_PKG_VERSION"));
    for line in crate::ATTRIBUTION {
        text.push_str(line);
        text.push('\n');
    }
    text
}

pub(crate) trait DeviceSources {
    fn usb_devices(&self) -> Result<Vec<UsbDeviceInfo>, String>;
    fn paired_devices(&self) -> Result<Vec<PairedDevice>, String>;
    fn audio_outputs(&self) -> Result<Vec<String>, String>;
    fn audio_inputs(&self) -> Result<Vec<String>, String>;
}

pub(crate) struct SystemDevices;

impl DeviceSources for SystemDevices {
    fn usb_devices(&self) -> Result<Vec<UsbDeviceInfo>, String> {
        let host = cars_platform::usb_host().map_err(|error| error.to_string())?;
        host.devices().map_err(|error| error.to_string())
    }

    fn paired_devices(&self) -> Result<Vec<PairedDevice>, String> {
        let bluetooth = cars_platform::bluetooth().map_err(|error| error.to_string())?;
        bluetooth.paired_devices().map_err(|error| error.to_string())
    }

    fn audio_outputs(&self) -> Result<Vec<String>, String> {
        Err("audio device listing is not available in this build".into())
    }

    fn audio_inputs(&self) -> Result<Vec<String>, String> {
        Err("audio device listing is not available in this build".into())
    }
}

pub(crate) fn is_iphone(device: &UsbDeviceInfo) -> bool {
    device.vendor_id == APPLE_VENDOR_ID && device.product_id & 0xff00 == 0x1200
}

fn is_phone(device: &PairedDevice) -> bool {
    (device.class_of_device >> 8) & 0x1f == MAJOR_CLASS_PHONE
}

pub(crate) fn list_devices(out: &mut dyn Write, sources: &dyn DeviceSources) -> io::Result<()> {
    writeln!(out, "iPhones on USB:")?;
    match sources.usb_devices() {
        Ok(devices) => {
            let iphones: Vec<&UsbDeviceInfo> = devices.iter().filter(|device| is_iphone(device)).collect();
            if iphones.is_empty() {
                writeln!(out, "  none")?;
            }
            for device in iphones {
                write!(out, "  {:04x}:{:04x}", device.vendor_id, device.product_id)?;
                if let Some(serial) = &device.serial {
                    write!(out, "  {serial}")?;
                }
                writeln!(out, "  ({})", device.key)?;
            }
        }
        Err(error) => writeln!(out, "  unavailable: {error}")?,
    }

    writeln!(out, "phones paired over Bluetooth:")?;
    match sources.paired_devices() {
        Ok(devices) => {
            let phones: Vec<&PairedDevice> = devices.iter().filter(|device| is_phone(device)).collect();
            if phones.is_empty() {
                writeln!(out, "  none")?;
            }
            for phone in phones {
                let connected = if phone.connected { "  connected" } else { "" };
                writeln!(
                    out,
                    "  {}  class=0x{:06X}  {}{connected}",
                    phone.address, phone.class_of_device, phone.name
                )?;
            }
        }
        Err(error) => writeln!(out, "  unavailable: {error}")?,
    }

    for (title, names) in [
        ("audio outputs:", sources.audio_outputs()),
        ("audio inputs:", sources.audio_inputs()),
    ] {
        writeln!(out, "{title}")?;
        match names {
            Ok(names) if names.is_empty() => writeln!(out, "  none")?,
            Ok(names) => {
                for name in names {
                    writeln!(out, "  {name}")?;
                }
            }
            Err(error) => writeln!(out, "  unavailable: {error}")?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(args).unwrap()
    }

    #[test]
    fn run_is_the_default() {
        let cli = parse(&["cars"]);
        assert_eq!(cli.command_or_run(), Command::Run);
        assert!(!cli.demo && !cli.version);
        assert_eq!(cli.transport, None);
        assert_eq!(cli.log_level, None);
        assert_eq!(parse(&["cars", "run"]).command_or_run(), Command::Run);
        assert_eq!(parse(&["cars", "devices"]).command_or_run(), Command::Devices);
    }

    #[test]
    fn flags_parse_before_or_after_the_command() {
        let cli = parse(&[
            "cars",
            "--demo",
            "--transport",
            "wired",
            "--config",
            "/tmp/cars/config.toml",
            "--log-level",
            "debug",
        ]);
        assert!(cli.demo);
        assert_eq!(cli.transport, Some(Transport::Wired));
        assert_eq!(cli.transport_or(Transport::Wireless), Transport::Wired);
        assert_eq!(cli.log_level, Some(LogLevel::Debug));
        assert_eq!(cli.config_path().unwrap(), PathBuf::from("/tmp/cars/config.toml"));
        assert_eq!(cli.config_dir().unwrap(), PathBuf::from("/tmp/cars"));

        let after = parse(&["cars", "run", "--transport", "wireless", "--log-level", "warn"]);
        assert_eq!(after.transport, Some(Transport::Wireless));
        assert_eq!(after.log_level, Some(LogLevel::Warning));
        assert_eq!(parse(&["cars"]).transport_or(Transport::Auto), Transport::Auto);
    }

    #[test]
    fn bad_values_are_refused() {
        assert!(Cli::try_parse_from(["cars", "--transport", "usb"]).is_err());
        assert!(Cli::try_parse_from(["cars", "--log-level", "loud"]).is_err());
        assert!(Cli::try_parse_from(["cars", "fly"]).is_err());
    }

    #[test]
    fn a_bare_config_file_lives_in_the_working_directory() {
        let cli = parse(&["cars", "--config", "cars.toml"]);
        assert_eq!(cli.config_dir().unwrap(), PathBuf::from("."));
    }

    #[test]
    fn the_default_config_is_in_the_platform_folder() {
        if let Some(dir) = config::default_config_dir() {
            let cli = parse(&["cars"]);
            assert_eq!(cli.config_path().unwrap(), dir.join("config.toml"));
            assert_eq!(cli.config_dir().unwrap(), dir);
            assert!(dir.ends_with("cars"));
        }
    }

    #[test]
    fn version_prints_every_attribution() {
        assert!(parse(&["cars", "--version"]).version);
        assert!(parse(&["cars", "-V"]).version);
        let text = version_text();
        assert!(text.starts_with(&format!("cars {}\n", env!("CARGO_PKG_VERSION"))));
        for name in [
            "ChairPlay",
            "DiPlay",
            "xcertplay",
            "LIVI",
            "GNU General Public License, version 3",
        ] {
            assert!(text.contains(name), "{name}");
        }
    }

    struct Fixed {
        usb: Result<Vec<UsbDeviceInfo>, String>,
        paired: Result<Vec<PairedDevice>, String>,
    }

    impl DeviceSources for Fixed {
        fn usb_devices(&self) -> Result<Vec<UsbDeviceInfo>, String> {
            self.usb.clone()
        }

        fn paired_devices(&self) -> Result<Vec<PairedDevice>, String> {
            self.paired.clone()
        }

        fn audio_outputs(&self) -> Result<Vec<String>, String> {
            Ok(vec!["Speakers".into(), "Headphones".into()])
        }

        fn audio_inputs(&self) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
    }

    fn listing(sources: &Fixed) -> String {
        let mut out = Vec::new();
        list_devices(&mut out, sources).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn devices_lists_iphones_phones_and_audio() {
        let sources = Fixed {
            usb: Ok(vec![
                UsbDeviceInfo {
                    key: "1-2".into(),
                    vendor_id: APPLE_VENDOR_ID,
                    product_id: 0x12a8,
                    serial: Some("00008030-001A2C3E0E12802E".into()),
                    device_class: 0,
                },
                UsbDeviceInfo {
                    key: "1-4".into(),
                    vendor_id: APPLE_VENDOR_ID,
                    product_id: 0x029c,
                    serial: None,
                    device_class: 0,
                },
                UsbDeviceInfo {
                    key: "1-3".into(),
                    vendor_id: 0x1a86,
                    product_id: 0x5512,
                    serial: None,
                    device_class: 0xff,
                },
            ]),
            paired: Ok(vec![
                PairedDevice {
                    name: "iPhone".into(),
                    address: "AA:BB:CC:DD:EE:FF".into(),
                    class_of_device: 0x7a020c,
                    connected: true,
                },
                PairedDevice {
                    name: "Headset".into(),
                    address: "11:22:33:44:55:66".into(),
                    class_of_device: 0x240404,
                    connected: false,
                },
            ]),
        };
        assert_eq!(
            listing(&sources),
            "iPhones on USB:\n  05ac:12a8  00008030-001A2C3E0E12802E  (1-2)\n\
             phones paired over Bluetooth:\n  AA:BB:CC:DD:EE:FF  class=0x7A020C  iPhone  connected\n\
             audio outputs:\n  Speakers\n  Headphones\n\
             audio inputs:\n  none\n"
        );
    }

    #[test]
    fn devices_reports_what_it_cannot_list() {
        let sources = Fixed {
            usb: Err("no USB backend for this system".into()),
            paired: Ok(Vec::new()),
        };
        assert_eq!(
            listing(&sources),
            "iPhones on USB:\n  unavailable: no USB backend for this system\n\
             phones paired over Bluetooth:\n  none\n\
             audio outputs:\n  Speakers\n  Headphones\n\
             audio inputs:\n  none\n"
        );
    }
}
