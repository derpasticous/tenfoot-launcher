# Tenfoot: configuration examples

Companion file to [tenfoot-research.md](tenfoot-research.md). **Every example on this page is untested.** They were written from the documentation and source code cited in the report and have not been run on any machine. Treat them as starting points to check against the real system, not as working configuration.

## 1. labwc: a Home key that always reaches the launcher

File: `~/.config/labwc/rc.xml`. The binding uses `overrideInhibition`, which exists in labwc 0.20.3 but not in Debian 13's labwc 0.8.3 (see question 3 of the report).

```xml
<?xml version="1.0"?>
<labwc_config>
  <keyboard>
    <!-- KEY_HOMEPAGE: the Home key on many remote controls and keyboards -->
    <keybind key="KEY_HOMEPAGE">
      <action name="Execute" command="tenfoot --toggle"/>
    </keybind>
  </keyboard>
</labwc_config>
```

Notes:

- `--toggle` is a command-line switch Tenfoot has to provide: it shows the launcher if it is hidden and hides it otherwise. When a second instance is started, it should only tell the running instance to toggle.
- The attribute that makes the binding work over a game that inhibits shortcuts is written on the `keybind` element: `<keybind key="KEY_HOMEPAGE" overrideInhibition="true">`. Check the exact spelling against `man labwc-actions` and `man labwcrc` of the release you build.
- On labwc 0.8.3 this attribute is ignored, so a full-screen game that inhibits shortcuts also blocks this key.
- To find out which key code a remote sends, run `libinput debug-events` or `evtest` from the `libinput-tools` and `evtest` packages, and press the button.

An alternative binding is `ToggleShowDesktop`, which hides all application windows so that the launcher becomes visible. It also exists only in newer labwc releases.

## 2. labwc: give the session a desktop name

Several `.desktop` files show themselves only on named desktops (`OnlyShowIn`, `NotShowIn`). Tenfoot's filtering compares those names with `XDG_CURRENT_DESKTOP`, so the session should set it. For example in the systemd unit or script that starts labwc:

```sh
export XDG_CURRENT_DESKTOP=Tenfoot
export XDG_SESSION_DESKTOP=Tenfoot
exec labwc
```

## 3. AMD GPU: switching the HD 8330E to amdgpu

Not recommended on Debian 13's stock kernel (see question 5). Shown for tests with the backports kernel or for comparison on the same kernel.

File: `/etc/modprobe.d/amdgpu-cik.conf`

```
# Move Sea Islands (CIK) GPUs such as the HD 8330E from radeon to amdgpu.
# Both parameters are needed: radeon has to let go before amdgpu takes over.
options radeon cik_support=0
options amdgpu cik_support=1
```

Then rebuild the initramfs (`update-initramfs -u`) and reboot. To return to the default, delete the file and rebuild the initramfs again. On kernel 6.12 the `radeon` driver binds by default and no file is needed.

For a newer Mesa on the `radeon` driver (Mesa 27 and later refuse it by default), the temporary switch is the environment variable `AMD_DEBUG=use_radeon`, set for the application or the session. The cleaner solution is the backports kernel, where amdgpu is the default for these GPUs.

## 4. Access to `/dev/input` for the desktop build

Systemd gives a logged-in user access only to joystick devices. A remote that acts as a keyboard is readable only by root and by members of the `input` group. Two ways to allow it:

- Add the user to the group: `usermod -aG input <user>`, then log in again.
- Or install a udev rule for one device. The example below matches a device by its vendor and product ID, which you can read from `lsusb`:

File: `/etc/udev/rules.d/60-tenfoot-remote.rules`

```
# Replace 1234 and 5678 with the vendor and product ID of the remote.
SUBSYSTEM=="input", ATTRS{idVendor}=="1234", ATTRS{idProduct}=="5678", TAG+="uaccess"
```

Run `udevadm control --reload && udevadm trigger` afterwards. Group membership gives access to all input devices, including the keyboard; the rule limits it to one device and is the narrower choice.

## 5. Backports: available, but installed only on request

This follows Debian's own instructions. With this configuration, packages from backports are not installed unless asked for.

File: `/etc/apt/sources.list.d/trixie-backports.list`

```
deb https://deb.debian.org/debian trixie-backports main
```

Non-free firmware and drivers from backports need the extra components, for example `main non-free-firmware non-free`.

```sh
apt install linux-image-amd64/trixie-backports
apt install mesa-va-drivers/trixie-backports
```

Backported packages are pinned at priority 100, so an explicit `/trixie-backports` is needed at install time, and ordinary upgrades then follow backports for those packages only.

## 6. Firmware sets for the image

The package names are listed here for convenience; sizes and backports versions are in [tenfoot-packages.md](tenfoot-packages.md).

```sh
# Graphics, sound and Bluetooth: 10 packages, 187.9 MiB installed
apt install firmware-linux firmware-misc-nonfree firmware-amd-graphics \
    firmware-intel-graphics firmware-intel-misc firmware-intel-sound \
    firmware-sof-signed bluez-firmware firmware-cirrus wireless-regdb

# Wi-Fi: 7 more packages, 304.6 MiB installed (leave out for the Wyse 5020)
apt install firmware-iwlwifi firmware-realtek firmware-brcm80211 \
    firmware-atheros firmware-libertas firmware-mediatek firmware-ti-connectivity

# Only on machines with an NVIDIA GPU
apt install firmware-nvidia-graphics
```

## 7. Reading `.desktop` files: the rules to implement

A short checklist derived from the Desktop Entry Specification 1.5 (question 6 of the report).

1. Build the search path: `$XDG_DATA_HOME/applications` (default `~/.local/share/applications`), then `applications/` below each directory of `XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`), then `/var/lib/snapd/desktop/applications` if it exists.
2. For each `.desktop` file compute its ID: the path below the `applications` directory with `/` replaced by `-`. Keep the first file found for an ID.
3. Read `Type`, `Name`, `Icon`, `Exec`, `TryExec`, `Path`, `Terminal`, `NoDisplay`, `Hidden`, `OnlyShowIn`, `NotShowIn` and `Categories`.
4. Show an entry when: `Type` is `Application`, `Hidden` is not true, `NoDisplay` is not true, `TryExec` is empty or names a program in `PATH`, and the desktop name of the session is allowed by `OnlyShowIn` and `NotShowIn`.
5. Parse `Exec`: split at unquoted spaces, respect double quotes and backslash escapes, turn `%%` into `%`. Replace `%f`, `%u`, `%F`, `%U` with the files or addresses being opened, or remove them when there are none; replace `%c` with the entry's name and `%i` with its icon argument; remove `%k`.
6. Start the program with the working directory from `Path`, or the home directory when it is missing.

A Rust sketch for the `Exec` handling, written to show the idea; it has not been compiled:

```rust
/// Split an Exec string into arguments: quotes group words, a backslash escapes
/// the next character, "%%" becomes a literal "%". Field codes are left in place.
fn split_exec(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut chars = exec.chars().peekable();
    let mut in_quotes = false;
    let mut had_char = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(&n) = chars.peek() {
                    cur.push(n);
                    chars.next();
                }
                had_char = true;
            }
            '"' => {
                in_quotes = !in_quotes;
                had_char = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if had_char {
                    args.push(std::mem::take(&mut cur));
                }
                had_char = false;
            }
            c => {
                cur.push(c);
                had_char = true;
            }
        }
    }
    if had_char {
        args.push(cur);
    }
    args
}

/// Remove the field codes of a launch without file arguments.
/// (%c, the entry name, is replaced; the other codes are dropped.)
fn expand_without_files(arg: &str, name: &str) -> String {
    let mut out = String::new();
    let mut chars = arg.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('c') => out.push_str(name),
            Some('f') | Some('F') | Some('u') | Some('U') | Some('i') | Some('k') => {}
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}
```

The specification has more details than this sketch handles, among them the rule that an argument consisting only of a field code is removed as a whole argument. Before relying on own code, compare its results with `gio launch <file>` on real `.desktop` files from `/usr/share/applications`.

## 8. Automatic screen rotation on a convertible

labwc rotates an output on request and has no automatic rotation. A helper can watch the orientation published by `iio-sensor-proxy` and rotate the built-in display.

```sh
#!/bin/sh
# Untested sketch: rotates the output named eDP-1 when the accelerometer changes.
# Requires iio-sensor-proxy and wlr-randr. Check the output name with: wlr-randr
ORIENT=$(gdbus call --system --dest net.hadess.SensorProxy \
    --object-path /net/hadess/SensorProxy \
    --method org.freedesktop.DBus.Properties.Get \
    net.hadess.SensorProxy AccelerometerOrientation)
```

The script needs to subscribe to changes (`gdbus monitor` or a D-Bus `PropertiesChanged` subscription) and map each reported orientation to a `wlr-randr --output eDP-1 --transform` value. The property names and the list of orientations have to be checked with `gdbus introspect --system --dest net.hadess.SensorProxy --object-path /net/hadess/SensorProxy` on the device. The tablet-mode switch is not published by this service; read it from the input device instead.

## 9. Kernel parameters for the NVIDIA proprietary driver

The VA-API bridge for NVIDIA requires modesetting by the NVIDIA driver. On the kernel command line:

```
nvidia-drm.modeset=1
```

## 10. grub-btrfs daemon

The daemon that adds snapshots to the boot menu watches a directory and needs `inotify-tools`:

```sh
grub-btrfsd --syslog /.snapshots
```

The directory must be the one snapper is configured to use. Start and enable the service that comes with grub-btrfs (`grub-btrfsd.service`), and check the snapshot path of your snapper configuration first.
