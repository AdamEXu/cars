# Setting up cars

cars connects an iPhone in one of two ways:

- **Wired:** a USB cable.
- **Wireless:** Bluetooth to start the session, then Wi-Fi on a shared network for CarPlay itself.

| | Wired | Wireless |
|---|---|---|
| Linux | direct USB | Bluetooth (BlueZ) + Wi-Fi |
| macOS | through Apple's own usbmuxd | **unverified** |
| Windows | direct USB, needs a driver swap, **unverified** | Bluetooth + Wi-Fi |

Unverified means nobody has run that path end to end yet. Try it and report what happens.

Every setup needs an MFi identity first (see [MFi identity](#mfi-identity)). Without one, every connection stops at iAP2 authentication.

## Contents

- [Configuration directory](#configuration-directory)
- [MFi identity](#mfi-identity)
- [Wi-Fi](#wi-fi)
- [Linux](#linux)
- [macOS](#macos)
- [Windows](#windows)

## Configuration directory

| System | Directory |
|---|---|
| Linux | `$XDG_CONFIG_HOME/cars`, by default `~/.config/cars` |
| macOS | `~/Library/Application Support/cars` |
| Windows | `%APPDATA%\cars`, for example `C:\Users\you\AppData\Roaming\cars` |

On the first run cars writes `config.toml` there, with every setting present and commented. Use `--config <file>` to load a different file. The same directory holds the pairing records and logs cars creates; leave those files alone.

`cars devices` lists the USB iPhones and paired Bluetooth phones it can see. Audio device listing is currently unavailable.

## MFi identity

**No MFi identity is shipped with cars.** CarPlay needs an Apple MFi accessory identity to authenticate to the iPhone, and you have to supply your own in one of two forms.

**Key files.** Put both files, with these exact names, in the `mfi` folder inside the configuration directory:

| File | Contents |
|---|---|
| `identity.pk8` | the accessory's private key (PKCS #8) |
| `certificate.p7b` | the accessory's certificate (PKCS #7) |

For example on Linux:

```sh
mkdir -p ~/.config/cars/mfi
cp identity.pk8 certificate.p7b ~/.config/cars/mfi/
chmod 700 ~/.config/cars/mfi
chmod 600 ~/.config/cars/mfi/*
```

To keep them elsewhere, set `directory` in the `[mfi]` section of `config.toml`. Never commit these files or share them: the repository ignores `*.pk8` and `*.p7b` for that reason, and cars never writes them to its logs.

**Coprocessor.** An Apple MFi authentication chip on a CH341 USB-to-I2C adapter (USB ID `1a86:5512`). Set `ch341 = true` in `[mfi]`. On Linux the adapter needs the udev rule below; on Windows it needs the WinUSB or libusbK driver (install it with Zadig as in [Wired (unverified)](#wired-unverified)).

## Wi-Fi

Wireless CarPlay runs over a Wi-Fi network that both devices are on. cars sends that network's name and password to the iPhone so it can join.

With `ssid` blank in `[wifi]` (the default), cars uses the Wi-Fi network the computer is on and the password the system saved for it, and logs the network's name and security (never the password). `cars wifi` shows which network that is.

- **macOS:** the password comes from the System keychain, so macOS asks you to allow it when cars starts.
- **Linux:** NetworkManager (`nmcli`) gives the active network and its saved password.
- **Windows:** `netsh wlan` gives the connected network and its saved profile's key.

If that fails (the computer is on Ethernet, the keychain request was denied, or the system cannot tell), set the network in the config instead:

```toml
[wifi]
ssid = "HomeNetwork"
passphrase = "the network password"
security = "wpa2"
```

- **Same LAN.** The iPhone joins by Wi-Fi; the computer can be on Wi-Fi or Ethernet, but on the same network. The network must let devices reach each other: most home networks do, guest networks and networks with client isolation usually don't.
- **Security.** `wpa2` (WPA2 Personal), `wpa3-transition` (a network that accepts both WPA2 and WPA3) or `open` (no password; leave `passphrase` empty). WPA3-only networks and enterprise (802.1X) networks don't work.
- **Interface.** If the computer has more than one network adapter on the LAN, set `interface` to the one to use.
- Hotspots shared by the computer itself are not supported.

cars keeps the passphrase out of its logs.

## Linux

### Build

Install Rust with [rustup](https://rustup.rs), then the build dependencies: a C toolchain, CMake, Clang, pkg-config, and the ALSA, libudev and D-Bus headers.

```sh
# Arch
sudo pacman -S --needed base-devel cmake clang pkgconf alsa-lib systemd-libs dbus
# Debian, Ubuntu
sudo apt install build-essential cmake clang pkg-config libasound2-dev libudev-dev libdbus-1-dev
# Fedora
sudo dnf install gcc cmake clang pkgconf-pkg-config alsa-lib-devel systemd-devel dbus-devel
```

```sh
cargo build --release
./target/release/cars
```

### USB access (udev rule)

cars talks to the iPhone directly, so your user needs access to Apple USB devices (vendor `05ac`) and to the CH341 adapter (`1a86:5512`). [`packaging/linux/70-cars.rules`](../packaging/linux/70-cars.rules) grants them to whoever is logged in at the seat, through `uaccess`:

```sh
sudo install -m 0644 packaging/linux/70-cars.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=usb --action=change
```

Then unplug and replug the iPhone. Keep the file name: rules must sort before `73-seat-late.rules` for `uaccess` to apply. Over SSH, without a local login session, `uaccess` grants nothing.

### usbmuxd must not run

For direct USB, cars must own the iPhone. `usbmuxd` (part of libimobiledevice) grabs it as soon as it is plugged in, and udev starts it automatically. Either uninstall it, or stop and mask it:

```sh
sudo systemctl stop usbmuxd
sudo systemctl mask usbmuxd
```

`sudo systemctl unmask usbmuxd` undoes this. While it is masked, tools that rely on usbmuxd (`idevicepair`, `ifuse`, iPhone file access in a file manager) don't work.

### Bluetooth pairing (wireless)

Pair the iPhone once with BlueZ. Open Settings > Bluetooth on the iPhone and keep that screen open so the phone stays visible, then:

```text
$ bluetoothctl
[bluetooth]# power on
[bluetooth]# agent on
[bluetooth]# default-agent
[bluetooth]# scan on
          ... wait until the iPhone's name appears with its address ...
[bluetooth]# pair AA:BB:CC:DD:EE:FF
          ... confirm the same code with "yes" here and Pair on the iPhone ...
[bluetooth]# trust AA:BB:CC:DD:EE:FF
[bluetooth]# scan off
[bluetooth]# quit
```

Put the address in the config:

```toml
[bluetooth]
iphone_address = "AA:BB:CC:DD:EE:FF"
```

The `bluetooth` service must be running (`systemctl enable --now bluetooth`). If BlueZ refuses access to your user, add it to the `bluetooth` group on distributions that have one, and log in again.

If a host firewall (ufw, firewalld, nftables) is on, allow the ports listed under [Windows firewall](#firewall).

## macOS

### Build

```sh
xcode-select --install
brew install cmake
```

Install Rust with [rustup](https://rustup.rs), then:

```sh
cargo build --release
./target/release/cars
```

### Wired

macOS keeps its own drivers on the iPhone, and cars talks to it through Apple's usbmuxd, so the iPhone has to trust the Mac before cars can use it:

1. Plug the iPhone in and unlock it.
2. Open Finder and select the iPhone in the sidebar.
3. Click **Trust** in Finder, then tap **Trust** on the iPhone and enter its passcode.

Do this once per Mac. No driver changes are needed.

### Wireless (unverified)

1. Put the iPhone's address in `[bluetooth] iphone_address` (`cars devices` shows it). An iPhone on the same Apple ID as the Mac is listed there through iCloud without a Bluetooth pairing, which the iAP2 channel needs: on the first wireless start cars pairs it, so keep the iPhone unlocked and tap **Pair** when it asks (the log shows the same code). An iPhone paired in System Settings > Bluetooth needs nothing more.
2. Allow Bluetooth for the app you start cars from. macOS asks on the first run; if you declined, turn it on in System Settings > Privacy & Security > Bluetooth for Terminal (or iTerm, or your editor's terminal).
3. Allow Local Network for the same app in System Settings > Privacy & Security > Local Network, or the iPhone can't reach cars over Wi-Fi.
4. If the macOS firewall is on, allow incoming connections for `cars` when asked.

Join the Mac to the Wi-Fi network the iPhone should use, or fill in the [Wi-Fi](#wi-fi) section of the config.

## Windows

### Build

Install Rust with [rustup](https://rustup.rs) (the default MSVC toolchain), the Visual Studio Build Tools with the **Desktop development with C++** workload, and [CMake](https://cmake.org/download/). Then:

```bat
cargo build --release
target\release\cars.exe
```

For wired, build with the libusb backend instead:

```bat
cargo build --release -p cars-app --features cars-platform/usb-libusb
```

### Bluetooth pairing (wireless)

Pair the iPhone once in Settings > Bluetooth & devices > Add device > Bluetooth, as you would headphones: keep the iPhone's Settings > Bluetooth screen open, pick it in the list and confirm the code on both. Put its address in `[bluetooth] iphone_address` (`cars devices` shows it).

### Firewall

The iPhone connects in to cars, so Windows Firewall has to let it. On the first run Windows asks whether to allow `cars.exe`; allowing it on private networks is usually enough. To add the rules by hand, run these in a Command Prompt opened as administrator, with the full path to your `cars.exe`:

```bat
netsh advfirewall firewall add rule name="cars CarPlay inbound" dir=in action=allow program="C:\path\to\cars.exe" protocol=TCP localport=7000-7010,49152-65535
netsh advfirewall firewall add rule name="cars CarPlay inbound" dir=in action=allow program="C:\path\to\cars.exe" protocol=UDP localport=49152-65535
netsh advfirewall firewall add rule name="cars CarPlay inbound" dir=in action=allow program="C:\path\to\cars.exe" protocol=UDP localport=5353
```

| Port | Used for |
|---|---|
| TCP 7000 (7000-7010 opened) | AirPlay control |
| TCP and UDP 49152-65535 | the ephemeral ports of the video, audio and timing streams |
| UDP 5353 | mDNS (Bonjour), so the iPhone finds cars |

The rules name the program path, so add them again if `cars.exe` moves. A **Block** rule for `cars.exe`, left by declining Windows' prompt, wins over any allow rule: delete it in Windows Defender Firewall > Advanced settings > Inbound Rules. To remove cars' rules:

```bat
netsh advfirewall firewall delete rule name="cars CarPlay inbound"
```

### Wired (unverified)

Windows' Apple driver doesn't let other programs select the iPhone's CarPlay configuration, so wired needs the generic libusbK driver on the phone instead.

> **Warning:** this replaces Apple's driver for that iPhone. Until you revert it, iTunes, the Apple Devices app and photo import don't see that phone on this PC. Other iPhones are not affected.

1. Plug the iPhone in, unlock it and tap Trust if asked.
2. Download and run [Zadig](https://zadig.akeo.ie).
3. Choose Options > **List All Devices**, and clear Options > **Ignore Hubs or Composite Parents**.
4. Pick the iPhone's entry whose USB ID starts with `05AC` and that is the whole device, not an `(Interface n)` entry.
5. Choose **libusbK** as the target driver and click **Replace Driver**.

If the phone shows up as a new device once cars switches it to CarPlay mode, repeat the steps for that entry.

**To revert:** open Device Manager, find the iPhone under **libusbK USB Devices**, right-click > **Uninstall device**, tick **Attempt to remove the driver for this device**, and click Uninstall. Unplug and replug the iPhone: Windows installs Apple's driver again. If the libusbK driver still comes back, list it with `pnputil /enum-drivers`, find the `oemNN.inf` whose provider is libusbK, and remove it from an administrator prompt with `pnputil /delete-driver oemNN.inf /uninstall`.
