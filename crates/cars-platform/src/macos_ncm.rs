// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

use std::net::{IpAddr, Ipv6Addr};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cars_usb::{SystemNcmInterface, SystemNcmLookup, UsbError};

use crate::NicSnapshot;

const IOREG: &str = "/usr/sbin/ioreg";
const IOREG_ARGS: [&str; 6] = ["-r", "-n", "iPhone", "-l", "-w", "0"];
const DEVICE_MARKER: &str = "+-o iPhone@";
const POLL_INTERVAL: Duration = Duration::from_millis(500);

const NCM_DATA_CLASSES: [&str; 2] = ["AppleUSBNCMData", "AppleUSBNCM11Data"];
const AQM_CLASS: &str = "AppleUSBEthernetHostAQM";
const RESTRICTED_MARKER: &str = "Restricted";

type IoregSource = Box<dyn Fn() -> Result<String, UsbError> + Send + Sync>;
type InterfaceSource = Box<dyn Fn() -> Vec<NicSnapshot> + Send + Sync>;

pub(crate) fn open() -> Arc<dyn SystemNcmLookup> {
    Arc::new(MacosNcmLookup {
        ioreg: Box::new(run_ioreg),
        interfaces: Box::new(system_interfaces),
        poll_interval: POLL_INTERVAL,
    })
}

struct MacosNcmLookup {
    ioreg: IoregSource,
    interfaces: InterfaceSource,
    poll_interval: Duration,
}

impl SystemNcmLookup for MacosNcmLookup {
    fn find(&self, udid: &str, timeout_millis: u64) -> Result<SystemNcmInterface, UsbError> {
        let started = Instant::now();
        let timeout = Duration::from_millis(timeout_millis);
        loop {
            let output = (self.ioreg)()?;
            let missing = match ncm_interface_name(&output, udid) {
                None => format!("no NCM interface for iPhone {udid} in the I/O Registry"),
                Some(name) => match resolve_interface(&name, &(self.interfaces)()) {
                    Some(found) => {
                        tracing::debug!(
                            "iPhone {udid} NCM interface {} index {} address {}",
                            found.name,
                            found.scope_id,
                            found.host_address
                        );
                        return Ok(found);
                    }
                    None => format!("NCM interface {name} of iPhone {udid} has no link-local address or MAC yet"),
                },
            };
            let elapsed = started.elapsed();
            if elapsed >= timeout {
                return Err(UsbError::TimedOut(format!("{missing} after {timeout_millis} ms")));
            }
            std::thread::sleep(self.poll_interval.min(timeout - elapsed));
        }
    }
}

fn run_ioreg() -> Result<String, UsbError> {
    let output = Command::new(IOREG)
        .args(IOREG_ARGS)
        .output()
        .map_err(|error| UsbError::DeviceUnavailable(format!("cannot run {IOREG}: {error}")))?;
    if !output.status.success() {
        return Err(UsbError::DeviceUnavailable(format!(
            "{IOREG} failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn system_interfaces() -> Vec<NicSnapshot> {
    netdev::get_interfaces()
        .into_iter()
        .map(|nic| NicSnapshot {
            display_name: nic.friendly_name.clone().unwrap_or_else(|| nic.name.clone()),
            addresses: nic
                .ipv4
                .iter()
                .map(|net| IpAddr::V4(net.addr()))
                .chain(nic.ipv6.iter().map(|net| IpAddr::V6(net.addr())))
                .collect(),
            mac: nic.mac_addr.map(|mac| mac.octets()),
            index: nic.index,
            up: nic.is_up(),
            is_p2p: nic.is_point_to_point(),
            name: nic.name,
        })
        .collect()
}

fn ncm_interface_name(ioreg: &str, udid: &str) -> Option<String> {
    let wanted = normalize_serial(udid);
    if wanted.is_empty() {
        return None;
    }
    ioreg
        .split(DEVICE_MARKER)
        .skip(1)
        .find(|block| {
            block
                .lines()
                .find_map(|line| property(line, "USB Serial Number"))
                .is_some_and(|serial| normalize_serial(serial) == wanted)
        })
        .and_then(ncm_bsd_name)
}

fn ncm_bsd_name(device_block: &str) -> Option<String> {
    let mut in_ncm_data = false;
    for line in device_block.lines() {
        if let Some(class) = property(line, "IOClass") {
            if class.contains(RESTRICTED_MARKER) || class == AQM_CLASS {
                in_ncm_data = false;
            } else if NCM_DATA_CLASSES.contains(&class) {
                in_ncm_data = true;
            }
        } else if in_ncm_data && let Some(name) = property(line, "BSD Name") {
            return Some(name.to_string());
        }
    }
    None
}

fn property<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (_, value) = line.split_once(&format!("\"{key}\" = "))?;
    let value = value.trim();
    Some(
        value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value),
    )
}

fn normalize_serial(serial: &str) -> String {
    serial
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn resolve_interface(name: &str, interfaces: &[NicSnapshot]) -> Option<SystemNcmInterface> {
    let nic = interfaces.iter().find(|nic| nic.name == name)?;
    let host_mac = nic.mac?;
    let host_address = nic.addresses.iter().find_map(link_local)?;
    Some(SystemNcmInterface {
        name: nic.name.clone(),
        scope_id: nic.index,
        host_address,
        host_mac,
    })
}

fn link_local(address: &IpAddr) -> Option<Ipv6Addr> {
    match address {
        IpAddr::V6(v6) if v6.is_unicast_link_local() => Some(*v6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const SERIAL_A: &str = "00008110001A2B3C4D5E801E";
    const UDID_A: &str = "00008110-001A2B3C4D5E801E";
    const SERIAL_B: &str = "00008030000C11223344556E";
    const UDID_B: &str = "00008030-000C11223344556E";

    fn iphone(location: &str, serial: &str, interfaces: &str) -> String {
        format!(
            r#"+-o iPhone@{location}  <class IOUSBHostDevice, id 0x100001a2b, registered, matched, active, busy 0 (41 ms), retain 44>
    {{
      "sessionID" = 1180412318745
      "USB Product Name" = "iPhone"
      "idProduct" = 4776
      "iSerialNumber" = 3
      "IOCFPlugInTypes" = {{"9dc7b780-9ec0-11d4-a54f-000a27052861"="IOUSBHostFamily.kext/Contents/PlugIns/IOUSBLib.bundle"}}
      "USB Serial Number" = "{serial}"
      "kUSBSerialNumberString" = "{serial}"
      "idVendor" = 1452
      "USB Vendor Name" = "Apple Inc."
      "IOClass" = "IOUSBHostDevice"
    }}

  +-o AppleUSBHostLegacyClient  <class AppleUSBHostLegacyClient, id 0x100001a31, !registered, !matched, active, busy 0, retain 9>
  |   {{
  |     "IOClass" = "AppleUSBHostLegacyClient"
  |   }}
  |
  +-o AppleUSBHostCompositeDevice  <class AppleUSBHostCompositeDevice, id 0x100001a37, !registered, !matched, active, busy 0, retain 5>
  |   {{
  |     "IOClass" = "AppleUSBHostCompositeDevice"
  |   }}
  |
  +-o PTP@{location}  <class IOUSBHostInterface, id 0x100001a3c, registered, matched, active, busy 0 (2 ms), retain 7>
  |   {{
  |     "bInterfaceClass" = 6
  |     "IOClass" = "IOUSBHostInterface"
  |   }}
  |
{interfaces}"#
        )
    }

    fn ncm(number: u8, data_class: &str, bsd_name: &str) -> String {
        format!(
            r#"  +-o NCM Control@{number}  <class IOUSBHostInterface, id 0x100001b{number:02}, registered, matched, active, busy 0 (3 ms), retain 8>
  | | {{
  | |   "bInterfaceClass" = 2
  | |   "IOClass" = "IOUSBHostInterface"
  | | }}
  | |
  | +-o AppleUSBNCMControl  <class AppleUSBNCMControl, id 0x100001c{number:02}, !registered, !matched, active, busy 0, retain 6>
  |     {{
  |       "IOClass" = "AppleUSBNCMControl"
  |       "IOMatchedPersonality" = {{"IOClass"="AppleUSBNCMControl","bInterfaceSubClass"=13}}
  |     }}
  |
  +-o NCM Data@{number}  <class IOUSBHostInterface, id 0x100001d{number:02}, registered, matched, active, busy 0 (5 ms), retain 8>
  | | {{
  | |   "bInterfaceClass" = 10
  | |   "IOClass" = "IOUSBHostInterface"
  | | }}
  | |
  | +-o {data_class}  <class {data_class}, id 0x100001e{number:02}, registered, matched, active, busy 0 (4 ms), retain 10>
  |   | {{
  |   |   "IOClass" = "{data_class}"
  |   |   "IOMACAddress" = <6a1b2c3d4e5f>
  |   |   "IOMatchedPersonality" = {{"IOClass"="{data_class}","BSD Name"="ignored"}}
  |   | }}
  |   |
  |   +-o {bsd_name}  <class IOEthernetInterface, id 0x100001f{number:02}, registered, matched, active, busy 0 (2 ms), retain 9>
  |       {{
  |         "IOInterfaceType" = 6
  |         "IOInterfaceUnit" = 7
  |         "BSD Name" = "{bsd_name}"
  |         "IOPrimaryInterface" = No
  |       }}
  |
"#
        )
    }

    fn snapshot(name: &str, index: u32, addresses: &[&str], mac: Option<[u8; 6]>) -> NicSnapshot {
        NicSnapshot {
            name: name.into(),
            display_name: name.into(),
            addresses: addresses.iter().map(|a| a.parse().unwrap()).collect(),
            mac,
            index,
            up: true,
            is_p2p: false,
        }
    }

    const MAC: [u8; 6] = [0x6a, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f];

    #[test]
    fn one_iphone() {
        let output = iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBNCMData", "en7"));
        assert_eq!(ncm_interface_name(&output, UDID_A).as_deref(), Some("en7"));
        assert_eq!(ncm_interface_name(&output, SERIAL_A).as_deref(), Some("en7"));
        assert_eq!(
            ncm_interface_name(&output, &UDID_A.to_lowercase()).as_deref(),
            Some("en7")
        );
    }

    #[test]
    fn ncm11_data_class() {
        let output = iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBNCM11Data", "en12"));
        assert_eq!(ncm_interface_name(&output, UDID_A).as_deref(), Some("en12"));
    }

    #[test]
    fn two_iphones_picked_by_udid() {
        let output = format!(
            "{}{}",
            iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBNCMData", "en7")),
            iphone("02200000", SERIAL_B, &ncm(5, "AppleUSBNCMData", "en9")),
        );
        assert_eq!(ncm_interface_name(&output, UDID_A).as_deref(), Some("en7"));
        assert_eq!(ncm_interface_name(&output, UDID_B).as_deref(), Some("en9"));
        assert_eq!(ncm_interface_name(&output, "00008101-000000000000001E"), None);
        assert_eq!(ncm_interface_name(&output, "-"), None);
    }

    #[test]
    fn no_ncm_interface() {
        let output = iphone("01100000", SERIAL_A, "");
        assert_eq!(ncm_interface_name(&output, UDID_A), None);
        assert_eq!(ncm_interface_name("", UDID_A), None);
    }

    #[test]
    fn restricted_interface_skipped() {
        let interfaces = format!(
            "{}{}",
            ncm(5, "AppleUSBNCMRestrictedData", "en8"),
            ncm(7, "AppleUSBNCMData", "en10")
        );
        let output = iphone("01100000", SERIAL_A, &interfaces);
        assert_eq!(ncm_interface_name(&output, UDID_A).as_deref(), Some("en10"));

        let only_restricted = iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBNCMRestrictedData", "en8"));
        assert_eq!(ncm_interface_name(&only_restricted, UDID_A), None);
    }

    #[test]
    fn aqm_resets_the_match() {
        let output = iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBEthernetHostAQM", "en11"));
        assert_eq!(ncm_interface_name(&output, UDID_A), None);
    }

    #[test]
    fn resolves_index_link_local_address_and_mac() {
        let interfaces = [
            snapshot("lo0", 1, &["127.0.0.1", "::1", "fe80::1"], None),
            snapshot(
                "en7",
                23,
                &["169.254.10.20", "fd00::5", "fe80::681b:2cff:fe3d:4e5f"],
                Some(MAC),
            ),
        ];
        let found = resolve_interface("en7", &interfaces).unwrap();
        assert_eq!(found.name, "en7");
        assert_eq!(found.scope_id, 23);
        assert_eq!(
            found.host_address,
            "fe80::681b:2cff:fe3d:4e5f".parse::<Ipv6Addr>().unwrap()
        );
        assert_eq!(found.host_mac, MAC);
    }

    #[test]
    fn unresolved_without_link_local_address_or_mac() {
        assert!(resolve_interface("en7", &[snapshot("en7", 23, &["fd00::5"], Some(MAC))]).is_none());
        assert!(resolve_interface("en7", &[snapshot("en7", 23, &["fe80::1"], None)]).is_none());
        assert!(resolve_interface("en7", &[snapshot("en8", 24, &["fe80::1"], Some(MAC))]).is_none());
    }

    #[test]
    fn find_polls_until_the_interface_appears() {
        let polls = Arc::new(AtomicUsize::new(0));
        let counter = polls.clone();
        let lookup = MacosNcmLookup {
            ioreg: Box::new(|| Ok(iphone("01100000", SERIAL_A, &ncm(5, "AppleUSBNCMData", "en7")))),
            interfaces: Box::new(move || {
                if counter.fetch_add(1, Ordering::SeqCst) < 2 {
                    vec![snapshot("en7", 23, &[], Some(MAC))]
                } else {
                    vec![snapshot("en7", 23, &["fe80::2"], Some(MAC))]
                }
            }),
            poll_interval: Duration::from_millis(1),
        };
        let found = lookup.find(UDID_A, 5_000).unwrap();
        assert_eq!(found.scope_id, 23);
        assert_eq!(polls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn find_times_out() {
        let lookup = MacosNcmLookup {
            ioreg: Box::new(|| Ok(String::new())),
            interfaces: Box::new(Vec::new),
            poll_interval: Duration::from_millis(1),
        };
        let error = lookup.find(UDID_A, 20).err().unwrap();
        assert!(matches!(error, UsbError::TimedOut(_)), "{error:?}");
        assert!(error.to_string().contains("after 20 ms"), "{error}");
    }

    #[test]
    fn find_fails_fast_when_ioreg_fails() {
        let lookup = MacosNcmLookup {
            ioreg: Box::new(|| Err(UsbError::DeviceUnavailable("no ioreg".into()))),
            interfaces: Box::new(Vec::new),
            poll_interval: Duration::from_millis(1),
        };
        assert!(matches!(
            lookup.find(UDID_A, 60_000),
            Err(UsbError::DeviceUnavailable(_))
        ));
    }

    #[test]
    #[ignore = "needs an iPhone attached over USB; set CARS_IPHONE_UDID to pick one"]
    fn attached_iphone() {
        let output = run_ioreg().unwrap();
        let udid = std::env::var("CARS_IPHONE_UDID").unwrap_or_else(|_| {
            output
                .lines()
                .find_map(|line| property(line, "USB Serial Number"))
                .expect("no iPhone in the I/O Registry")
                .to_string()
        });
        println!("udid: {udid}");
        println!("ioreg interface: {:?}", ncm_interface_name(&output, &udid));
        let found = open().find(&udid, 10_000);
        match &found {
            Ok(found) => println!(
                "name: {} scope_id: {} host_address: {} host_mac: {:02x?}",
                found.name, found.scope_id, found.host_address, found.host_mac
            ),
            Err(error) => println!("error: {error}"),
        }
        found.unwrap();
    }
}
