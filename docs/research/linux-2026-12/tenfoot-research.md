# Tenfoot: research answers to seven questions

Date of this report: 2026-12-09. All sources were opened in December 2026. Versions are those in Debian 13's package indexes on that date; sizes were computed from the index and are listed in [tenfoot-packages.md](tenfoot-packages.md). Configuration sketches are in [tenfoot-config-examples.md](tenfoot-config-examples.md).

**Scope and method.** Debian package facts come from the `trixie` and `trixie-backports` package indexes on `deb.debian.org` and from unpacked `.deb` files. Kernel and Mesa behaviour was read from source code (Linux 6.12 and 7.x tags, Mesa main branch). Nothing was built or run on hardware: no image was built, no Flatpak was submitted and no test was done on the Wyse 5020 or any other device. Where a statement rests on a search-result snippet instead of an opened page, the text says so.

Tenfoot has two Linux forms, referred to below as **(A)** the ordinary program on someone's existing Linux desktop, and **(B)** the appliance image that boots straight into Tenfoot.

## Summary

| # | Question | Recommendation |
|---|---|---|
| 1 | Flatpak for (A) | Do not make Flathub the primary full-featured route. Ship an AppImage (plus a `.deb`); offer Flathub later as a reduced build. |
| 2 | Slint licence for (B) | Use GPLv3 for the appliance image. Keep the Royalty-free 2.0 licence for the desktop program (A). |
| 3 | Kiosk compositor | labwc, built from a current release (0.20.x), with Openbox as the X11 fallback. Drop cage. Use gamescope only as an optional per-game wrapper on newer GPUs. |
| 4 | Image builder | debos, with packages pinned to a dated snapshot. mkosi is a reasonable alternative. Do not use live-build. |
| 5 | HD 8330E on Debian 13 | Keep the default `radeon` driver on the stock kernel 6.12. Test `amdgpu` with the backports kernel before adopting it. Expect hardware decoding of H.264 only. |
| 6 | App discovery | Scan `applications/` under `XDG_DATA_DIRS` per the Desktop Entry Specification, add the Snap export directory, and launch by parsing `Exec` (or with `gio launch`). |
| 7 | Base and hardware support | Keep Debian 13 with backports as a per-machine option chosen at first run. Ship 17 firmware packages (492.5 MiB installed), not all 23 (1112.8 MiB). |

## 1. Flatpak for the desktop build (A)

### Recommendation

Do not build the full launcher as a Flatpak first. The two things Tenfoot needs most, starting other programs on the host and a Home key that works while another program is focused, are the two things the Flatpak sandbox is designed to stop. Ship an AppImage (and a `.deb`) as the full-featured desktop build. If you also want a Flathub listing, treat it as a reduced build: launching host programs through `flatpak-spawn --host`, and a Home key through the Global Shortcuts portal where the desktop supports it.

### Findings

**Starting host programs works, but it is a policy risk.** `flatpak-spawn --host` "runs the command unsandboxed on the host" and "requires access to the org.freedesktop.Flatpak D-Bus interface", granted with `--talk-name=org.freedesktop.Flatpak`. Flathub's linter reports this permission as the warning `finish-args-flatpak-spawn-access` ("finish-args has access to flatpak-spawn"), not as an error. Precedent exists: Pegasus Frontend, a game launcher on Flathub, is published with `--talk-name=org.freedesktop.Flatpak`, `--device=all`, `--filesystem=host:ro` and access to Steam's data directory.

**Flathub acceptance is uncertain.** Flathub's requirements say: "Host-dependent applications: Applications that rely on host components or complicated post installation setups for core functionality will not be accepted. Exceptions to this can be considered on a case by case basis. An example of an exception may be a desktop settings application." A launcher whose main job is starting host programs is host-dependent by nature. The linter page also states that "Passing the linter or receiving a linter exception does not approve an application's permissions. Permission moderation is separate." So the linter would let the manifest through with a warning, but acceptance depends on a case-by-case decision.

**Reading `/dev/input` needs two things.** Flatpak's `--device=input` option exposes "Input devices as exposed in /dev/input. This includes game controllers. Since Flatpak 1.15.6." Device access in the sandbox is only the first step. On the host, systemd's default rules put all input devices in the `input` group, give a logged-in user access through `uaccess` only for joysticks (`SUBSYSTEM=="input", ENV{ID_INPUT_JOYSTICK}=="?*", TAG+="uaccess"`), and relax the mode only for the `js*` nodes (`MODE="0664"`). A remote control or keyboard that presents itself as a keyboard therefore stays unreadable for a normal user unless that user is in the `input` group or a udev rule is installed. That is a host setup step, and it applies to the AppImage too.

**The sandbox-friendly Home key depends on the desktop.** The Global Shortcuts portal lets an application register shortcuts that "are activated regardless of the focused state of the application window". GNOME 48 added support: "apps can now create their own system-wide shortcuts … Apps must request permission to add global shortcuts". labwc and other wlroots compositors have no implementation of this portal (labwc discussion #3517), so on those desktops a Flatpak has no way to get a global Home key.

### Trade-offs

| Route | Gains | Costs |
|---|---|---|
| AppImage | No sandbox: host programs, host `.desktop` files and `/dev/input` are reachable. "No root needed. No system libraries changed" (AppImageKit README). | Needs FUSE on the host (or extraction before running). No built-in update mechanism. Menu entry and icon need separate desktop integration. You bundle every library that is not part of the base system. |
| Flatpak on Flathub | Sandboxed, easy install and automatic updates through GNOME Software or KDE Discover. | Host launching needs `--talk-name=org.freedesktop.Flatpak` (linter warning, policy risk). `/dev/input` needs host-side group or udev setup. A global Home key exists only on desktops with the Global Shortcuts portal. |
| Flathub, reduced | Wider reach for users who only need the launcher to start Flatpak and portal-aware apps. | Does not deliver the "start any host program" promise, so it is a different product, not the same one. |

### Sources

- flatpak-spawn(1) man page, opened December 2026: <https://man7.org/linux/man-pages/man1/flatpak-spawn.1.html>
- Flatpak documentation, Sandbox Permissions (`--device=input`, "Since Flatpak 1.15.6"): <https://docs.flatpak.org/en/latest/sandbox-permissions.html>
- Flatpak command reference (`input` device permission, "Available since 1.15.6"): <https://docs.flatpak.org/en/latest/flatpak-command-reference.html>
- Flathub requirements (inclusion policy, "Host-dependent applications"): <https://docs.flathub.org/docs/for-app-authors/requirements>
- Flathub linter documentation: <https://docs.flathub.org/docs/for-app-authors/linter>
- flatpak-builder-lint, `flatpak_builder_lint/checks/finish_args.py`, commit 4c64ee4 (2026-12-02): <https://github.com/flathub/flatpak-builder-lint>
- Pegasus Frontend manifest on Flathub: <https://github.com/flathub/org.pegasus_frontend.Pegasus/blob/master/org.pegasus_frontend.Pegasus.yml>
- Steam manifest on Flathub: <https://github.com/flathub/com.valvesoftware.Steam/blob/master/com.valvesoftware.Steam.yml>
- systemd default rules, `50-udev-default.rules` and `70-uaccess.rules`: <https://github.com/systemd/systemd/blob/main/rules.d/50-udev-default.rules> and <https://github.com/systemd/systemd/blob/main/rules.d/70-uaccess.rules>
- Flatpak issue 5459 (udev rules called "a sysadmin-level thing"), seen as a search-result snippet only, page not opened: <https://github.com/flatpak/flatpak/issues/5459>
- XDG Desktop Portal, Global Shortcuts interface: <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html>
- GNOME 48 release notes (global shortcuts): <https://release.gnome.org/48/>
- labwc discussion #3517, support for global keyboard shortcuts: <https://github.com/labwc/labwc/discussions/3517>
- AppImageKit README ("No root needed"): <https://github.com/AppImage/AppImageKit/blob/master/README.md>
- AppImage documentation, troubleshooting (FUSE): <https://docs.appimage.org/user-guide/troubleshooting/index.html>

## 2. Slint licensing for the appliance image (B)

### Recommendation

Release the appliance image under **GPL version 3**. Do not rely on Slint's Royalty-free 2.0 licence for (B): an image that boots straight into Tenfoot as the kiosk interface of an appliance looks like the "embedded system" case that licence excludes, even though the hardware is an ordinary PC. The ordinary desktop program (A) is squarely inside the Royalty-free licence. If GPLv3 is not acceptable, the remaining option is a commercial licence from Slint.

### Findings

**What the Royalty-free licence covers.** The "Slint Royalty-free Desktop, Mobile, and Web Applications License Version 2.0" grants the right to distribute the software "as part of a Desktop, Mobile, or Web Application" and defines a Desktop Application as "a computer program that is designed to run on a general-purpose computer (PC or notebook), typically installed and executed locally on the computer's operating system".

**What it excludes.** "The License does not permit the use of the Software within Embedded Systems. An Embedded System is a computer system designed to perform a specific task within a larger mechanical or electrical system."

**How Slint itself draws the line.** The FAQ gives examples of embedded systems: "the controller driving the screen of an appliance, a point-of-sale terminal, or a car dashboard. The Commercial license or the GPL are suitable licenses for Slint for such systems." It continues: "It's not an embedded system when your application runs on a user's own general-purpose computer or phone, installed as one application among many. That's the desktop, mobile, and web case the Royalty-free License covers for free."

**Applying that to Tenfoot.** Form (A) is "one application among many" on a general-purpose computer: Royalty-free 2.0 applies, provided its attribution condition is met. Form (B) boots into Tenfoot, which then controls what the user can do: it is closer to "the controller driving the screen of an appliance" than to an application among many. A court could read "general-purpose computer (PC or notebook)" as being about the hardware, in which case (B) would be covered, but that reading is not safe to depend on without confirmation from Slint.

**The crate offers all three licences.** The `slint` crate's licence expression is `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`, so choosing GPLv3 is a matter of stating it, not of changing code. The current release is 1.19.1 (2026-11-24).

### Trade-offs

| Option | Cost | Obligations and risks |
|---|---|---|
| GPLv3 for the appliance project | None. | Anyone who distributes the image must provide its source, and a distributed image cannot combine Slint with licence-incompatible proprietary code. For an open-source project this is the normal way of working. |
| Commercial licence from Slint | Fee according to Slint's price list (not assessed here). | None beyond the contract. Removes the licence question for downstream appliance builders who want closed additions. |
| Royalty-free 2.0 for (B) | None. | Requires attribution. Its text excludes embedded systems, and (B) may be one. A written answer from Slint would settle it. |

### Sources

- Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0, in the Slint repository (master, December 2026): <https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md>
- Slint FAQ (embedded system examples): <https://github.com/slint-ui/slint/blob/master/FAQ.md>
- Slint licence page: <https://slint-ui.com/license.html>
- Licence expression in `api/rs/slint/Cargo.toml`: <https://github.com/slint-ui/slint/blob/master/api/rs/slint/Cargo.toml>
- Slint 1.19.1 release (2026-11-24): <https://github.com/slint-ui/slint/releases/tag/v1.19.1> and <https://github.com/slint-ui/slint/blob/master/CHANGELOG.md>
- GNU General Public License version 3, text as shipped by Debian in `/usr/share/common-licenses/GPL-3` (gnu.org was unreachable from the research environment, so no URL is given).

## 3. Kiosk compositor: labwc, cage, gamescope

### Recommendation

Use **labwc** as the Wayland kiosk compositor, built from a current release (0.20.x) instead of Debian's 0.8.3. Keep **Openbox** as the X11 fallback. Drop **cage**: it cannot bring the launcher back over a running application. Treat **gamescope** as an optional per-game wrapper for newer GPUs, not as the appliance compositor; it is a poor fit for the Wyse 5020.

### Findings

**labwc is a stacking compositor, which is what a launcher needs.** It describes itself as "An Openbox inspired wlroots-based stacking Wayland compositor". Any number of applications can be open at once, so a browser, Steam with several windows and a game are all ordinary clients. Its current source has these compositor actions, among others: `Close`, `Execute`, `Exit`, `Focus`, `Lower`, `NextWindow`, `Raise`, `ShowMenu`, `ToggleKeybinds`, `ToggleMaximize`, `ToggleShowDesktop`. Key bindings are declared in an `rc.xml` file, and a binding can carry `overrideInhibition`.

**Three ways to get the Home key and bring the launcher forward.**

1. A compositor key binding in `rc.xml` that runs the launcher (`<action name="Execute" …>`), or `ToggleShowDesktop` to reveal it. The compositor sees keys before clients do.
2. When an application asks for focus (the Wayland activation protocols), labwc focuses and raises that window. The launcher can use the same request when it is shown.
3. A window that hides a full-screen game's shortcuts, for example a game that uses the keyboard-shortcuts-inhibit protocol, blocks compositor bindings unless the binding sets `overrideInhibition="true"`. This attribute and the `ToggleShowDesktop` action exist in upstream 0.20.3 (released 2026-10-30). **Debian 13 ships labwc 0.8.3, which has neither.** On 0.8.3, a game that inhibits shortcuts also inhibits the Home key.

**cage is designed for one application.** Its manual page says: "Cage runs a single, maximized application. Cage can run multiple applications, but only a single one is visible at any point in time. User interaction and activities outside the scope of the running application are prevented." In its source, the only key handling in release builds is virtual-terminal switching; the Escape handler that terminates cage is compiled only in debug builds. There is no window cycling and no way to raise a hidden launcher by key. The current release is v0.3.1 (2026-06-30); Debian 13 ships 0.2.0.

**gamescope needs Vulkan and is built for one game at a time.** It is "the micro-compositor formerly known as steamcompmgr" that composites "with async Vulkan compute", and it "runs on Mesa + AMD or Intel". Vulkan on AMD GPUs comes from Mesa's RADV driver, which in current Mesa contains only an `amdgpu` kernel-interface implementation. On the Wyse 5020 the kernel module in use is `radeon` (see question 5), so gamescope has no Vulkan driver to run on there. gamescope is not in Debian 13; `trixie-backports` has 3.16.22.

### Trade-offs

| Choice | Gains | Costs |
|---|---|---|
| labwc 0.20.x, self-built | Many windows, `rc.xml` bindings, `overrideInhibition`, focus requests honoured, small footprint (Debian's package is 0.70 MiB). | You have to build labwc and its wlroots dependency yourself and keep them updated. There is no panel or launcher built in: Tenfoot must implement its own show and hide behaviour. |
| labwc 0.8.3 from Debian | packaged and maintained by Debian. | No `overrideInhibition` and no `ToggleShowDesktop`: a shortcut-inhibiting full-screen game blocks the Home key. |
| cage | Very small and simple. | Single visible application by design; not usable for a launcher that sits over other programs. |
| gamescope | Low-latency scaling and compositing for one game. | Needs Vulkan, has its own keyboard handling, and is absent from Debian 13's main archive. |
| Openbox (X11 fallback) | Well understood, available in Debian 13 (3.6.1). | X11 only; it is the fallback for machines where the Wayland session does not work. |

### Sources

- labwc web site ("An Openbox inspired wlroots-based stacking Wayland compositor"): <https://labwc.github.io/>
- labwc 0.20.3 release (2026-10-30): <https://github.com/labwc/labwc/releases/tag/0.20.3>
- labwc source, commit 82813b6 (2026-12-06): `src/action.c`, `src/config/rcxml.c`, `src/input/keyboard.c`: <https://github.com/labwc/labwc>
- labwc issue #1990, "Stylus input doesn't rotate" (2024): <https://github.com/labwc/labwc/issues/1990>
- cage README and manual page: <https://github.com/cage-kiosk/cage> and <https://github.com/cage-kiosk/cage/blob/master/cage.1.scd>
- cage v0.3.1 release (2026-06-30): <https://github.com/cage-kiosk/cage/releases/tag/v0.3.1>
- cage source, commit e6aa30e (2026-11-26), `seat.c`: <https://github.com/cage-kiosk/cage>
- gamescope README, commit 37c1d3f (2026-12-08): <https://github.com/ValveSoftware/gamescope>
- wlr-foreign-toplevel-management protocol: <https://github.com/swaywm/wlr-protocols/blob/master/unstable/wlr-foreign-toplevel-management-unstable-v1.xml>
- Debian 13 package index, 2026-12-09: `labwc` 0.8.3-1, `cage` 0.2.0-2, `openbox` 3.6.1-12+b2, `xwayland` 2:24.1.6-1, `gamescope` 3.16.22+ds-1~bpo13+1 (backports only).
- Mesa source, mirror of the main branch at commit 5ab55e4 (2026-12-09), `src/amd/vulkan/winsys/`: <https://github.com/chaotic-cx/mesa-mirror>

## 4. Image builder: mkosi, live-build, debos

### Recommendation

Use **debos** for the appliance image, and pin package versions to a dated Debian snapshot so that a build can be repeated later. Choose **mkosi** instead only if one declarative configuration and built-in reproducibility matter more to you than staying on the version Debian ships. Do not use **live-build**: it is built to produce live boot media, not an installed system with a snapshot layout.

None of the three tools includes snapper or grub-btrfs; in every case you add them with your own build steps.

### Findings

| Tool | Debian 13 version | How it is configured | btrfs subvolumes and boot loader | Reproducibility |
|---|---|---|---|---|
| mkosi | 25.3-7; upstream 27.1 | One INI-style configuration file plus an optional build script | Subvolumes are declared in a partition definition (`Subvolumes=`), but that "cannot be created without using loopback devices", so the build "cannot run unprivileged and the image build has to be done as the root user outside of any containers". Boot loader `grub` is supported. | Built in: `Seed=` and `SourceDateEpoch=` give deterministic identifiers and timestamps. |
| debos | 1.1.5-1+deb13u1; backports 1.1.8-2~bpo13+1 | A YAML recipe of steps, most of them shell scripts | Plain shell commands inside the image: create the filesystem, add subvolumes, configure snapper, install grub-btrfs. | Not built in: pin package versions and build from a snapshot archive. |
| live-build | 1:20250505+deb13u1 | A configuration directory with many options and hook scripts | The Debian Live manual describes it as producing live images for virtual machines, optical media and USB storage. | Not designed for installed images. |

**grub-btrfs is not in Debian.** It has to be vendored from its upstream repository or taken from another distribution's package. Use a version later than the one covered by advisory CVE-2026-25828 (published 2026-02-13), which covers "grub-btrfs through 2026-01-31". Its snapshot-listing daemon `grub-btrfsd` requires `inotify-tools`: "You must install inotify-tools before you can use grub-btrfsd."

**Debian's other pieces are current enough.** Debian 13 has `btrfs-progs` 6.14-1 (backports 7.3-1~bpo13+1) and `snapper` 0.10.6-1.2.

### Trade-offs

| Tool | Strengths | Weaknesses for Tenfoot |
|---|---|---|
| mkosi | One small configuration file, incremental builds and caching, reproducibility settings, wide use for Debian and Ubuntu images. | Debian's packaged version (25.3) is older than the 27.1 manual reviewed here, so either accept the older feature set or install mkosi yourself. Subvolume layouts force a privileged build with loop devices. snapper and grub-btrfs still need a build script. |
| debos | Fits the Debian toolchain, Debian-packaged, recipes are easy to read, and the btrfs, snapper and grub-btrfs steps are ordinary shell commands. Can build without root privileges inside its QEMU-based `fakemachine`. | Each build starts from scratch unless you add caching, and reproducible builds are something you engineer yourself. Recipes tend to grow into long shell scripts. |
| live-build | Mature for what it does: live and installer images. | It solves a different problem. Making it produce an installed btrfs layout with snapper and grub-btrfs means fighting its model. |

### Sources

- mkosi repository, commit 8ef8762 (2026-12-08), and the `mkosi(1)` manual for version 27.1 (text reviewed in December 2026; statements on `RepartOffline=no`, `Subvolumes=`, `Bootloader=`, `Seed=`, `SourceDateEpoch=`): <https://github.com/systemd/mkosi>
- mkosi issue #1534, "btrfs subvol: ReadOnly no longer possible due to repart": <https://github.com/systemd/mkosi/issues/1534>
- debos repository, commit 03a367f (2026-12-07): <https://github.com/go-debos/debos>
- Debian Live Manual, "The basics": <https://live-team.pages.debian.net/live-manual/html/live-manual/the-basics.en.html>
- grub-btrfs advisory CVE-2026-25828 (published 2026-02-13): <https://github.com/advisories/GHSA-2fcc-cgw7-6rrw>
- grub-btrfs repository, commit 38cd2fa (2026-08-24), README: <https://github.com/Antynea/grub-btrfs>
- Debian 13 package index, 2026-12-09: `mkosi`, `debos`, `live-build`, `btrfs-progs`, `snapper`.

## 5. The HD 8330E on Debian 13: radeon or amdgpu, and video decoding

### Recommendation

On Debian 13's stock kernel (6.12.117), keep the default: the **`radeon`** driver binds to the HD 8330E, and that is the configuration to ship and test. Do not add module parameters for `amdgpu` on this machine yet. Test `amdgpu` with the backports kernel (7.3.4) before moving, and plan the move for when the image takes Mesa 27 or newer. For video, expect hardware decoding of **H.264 only**; nothing else is decoded by the hardware on this GPU.

### Findings

**Which driver binds on the stock kernel.** The HD 8330E is a Kabini APU (PCI ID `1002:9830`, listed in the AMD driver's device table as `CHIP_KABINI`). Debian's kernel configuration enables both drivers and CIK support in amdgpu (`CONFIG_DRM_RADEON=m`, `CONFIG_DRM_AMDGPU=m`, `CONFIG_DRM_AMDGPU_SI=y`, `CONFIG_DRM_AMDGPU_CIK=y`). In Linux 6.12, amdgpu still steps back when radeon is present. Its help text says: "CIK is already supported in radeon. Support for CIK in amdgpu will be disabled by default and is still provided by radeon", and the driver reports: "Use radeon.cik_support=0 amdgpu.cik_support=1 to override."

**Newer kernels change the default.** In Linux 7.1 and 7.3, the driver's documentation reads: "CIK (Sea Islands) are second generation GCN GPUs, supported by both drivers: radeon (old) and amdgpu (new) … By default, CIK dedicated GPUs and APUs are supported by amdgpu." The current kernel manual gives `cik_support` the values "1 = enabled, 0 = disabled, -1 = default". Debian's backports kernel, `linux-image-7.3.4+deb13-amd64` (7.3.4-1~bpo13+1), has the same driver options enabled as the stock kernel.

**The display path differs between the two kernels.** In 6.12, amdgpu avoids its newer display code (Display Core) on Kabini unless explicitly asked to: "We have systems in the wild with these ASICs that require VGA support which is not supported with DC. Fallback to the non-DC driver here by default so as not to cause regressions." In 7.3 that fallback list no longer includes Kabini, so it uses Display Core by default. A user report on Batocera in 2022 described missing HDMI audio after moving from radeon to amdgpu on such a system (seen as a search-result snippet only). HDMI audio should therefore be tested on the real machine with each kernel, not assumed.

**Mesa works with both today, and will prefer amdgpu.** Debian 13 ships Mesa 25.0.7 and backports has 26.1.6; both work with either kernel module. In Mesa's main branch (read 2026-12-09) the RadeonSI driver refuses the `radeon` kernel module by default and prints: "Support of the radeon kernel module is disabled and will be removed in a future release. Switching to the amdgpu kernel module is recommended (default since Linux 7.1)." The escape hatch is `AMD_DEBUG=use_radeon`. Trade press reported the same kernel-side change in early 2026, but those pages blocked automated fetching and were not read.

**Vulkan is not available with `radeon`.** Mesa's RADV driver contains only an `amdgpu` kernel-interface implementation, so Vulkan on this APU requires `amdgpu`. That matters for gamescope (question 3) and for any game that needs Vulkan.

**Video decoding on the HD 8330E (UVD 4.2).** Mesa's capability table for this generation of hardware blocks gives:

| Codec | Decoded in hardware | Limit |
|---|---|---|
| H.264 (AVC) | Yes | Up to 2048 by 1152 pixels on this family, enough for 1080p. |
| MPEG-2, VC-1, MJPEG | Listed for this block | |
| HEVC (H.265) | No | Needs a GPU of the Carrizo family or newer. |
| VP9, AV1 | No | Only on GPUs with the newer VCN block. |

Software decoding in the CPU is the fallback for other codecs, which is a heavy load on a quad-core Jaguar APU.

### Trade-offs

| Choice | Gains | Costs |
|---|---|---|
| `radeon` on kernel 6.12 | The default that already works; the driver has its own HDMI audio support. | No Vulkan. Mesa 27 and later will need `AMD_DEBUG=use_radeon`, a temporary escape hatch. |
| `amdgpu` through module parameters on 6.12 | Vulkan becomes available. | Not the kernel's default for this chip; the older display path is used, and HDMI audio has been reported missing in such setups. |
| `amdgpu` with the backports kernel 7.3.4 | The kernel's own default; Display Core; the path Mesa recommends. | Requires the backports kernel on the device, which means larger updates and DKMS rebuilds for any out-of-tree driver. Still has only H.264 hardware decoding. |

### Sources

- Linux 6.12, `drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c`: <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c>
- Linux 6.12, `drivers/gpu/drm/amd/amdgpu/Kconfig`: <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/gpu/drm/amd/amdgpu/Kconfig>
- Linux 6.12, `drivers/gpu/drm/radeon/radeon_drv.c`: <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/gpu/drm/radeon/radeon_drv.c>
- Linux 6.12, `drivers/gpu/drm/amd/amdgpu/amdgpu_device.c`: <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/gpu/drm/amd/amdgpu/amdgpu_device.c>
- Linux 7.1 and 7.3, `drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c`: <https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c> and <https://raw.githubusercontent.com/torvalds/linux/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c>
- Linux 7.3, `drivers/gpu/drm/amd/amdgpu/amdgpu_device.c`: <https://raw.githubusercontent.com/torvalds/linux/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_device.c>
- Kernel documentation, AMDGPU module parameters (`cik_support`): <https://www.kernel.org/doc/html/latest/gpu/amdgpu/module-parameters.html>
- Debian kernel configuration, from the packages `linux-config-6.12` (6.12.117-1) and `linux-config-7.3` (7.3.4-1~bpo13+1).
- Mesa, mirror of the main branch at commit 5ab55e4 (2026-12-09): `src/amd/common/ac_video.c` (decode capabilities), `src/gallium/drivers/radeonsi/si_pipe.c` (kernel module selection): <https://github.com/chaotic-cx/mesa-mirror>
- Mesa environment variables (`AMD_DEBUG`): <https://docs.mesa3d.org/envvars.html>
- Debian 13 package index, 2026-12-09: Mesa 25.0.7-2+deb13u1 (backports 26.1.6-1~bpo13+1).
- Phoronix articles of 2026-01-29 and 2026-04-03 on the amdgpu default for these APUs: seen as search-result headlines only, not read.

## 6. App discovery: reading and launching `.desktop` files

### Recommendation

Implement the Desktop Entry Specification directly in the launcher. Scan the `applications/` directory under each element of `XDG_DATA_DIRS`, with the user's data directory first. Identify entries by desktop file ID and keep the first one found. Hide entries according to the specification's keys. Launch by parsing the `Exec` key yourself, or by handing the file to `gio launch`.

### Findings

**Where to look.** The specification (version 1.5, published 2020-04-27) looks for entries in `applications/` sub-directories of the directories in `$XDG_DATA_DIRS`; the user's own data directory has the highest priority. Sub-directories are allowed: the desktop file ID is the file's path below `applications/` with every `/` replaced by `-`. "If multiple files have the same desktop file ID, the first one in the $XDG_DATA_DIRS precedence order is used."

**Flatpak apps appear without extra code.** Flatpak's profile script adds `<installation>/exports/share` to `XDG_DATA_DIRS` for each installation. Their exported desktop files are therefore found by the same scan; their `Exec` lines start with `flatpak run`. On the appliance image the same applies to Flatpaks installed inside the appliance.

**Snap apps need one extra directory.** snapd exports desktop files to `/var/lib/snapd/desktop/applications`, named `<name>_<snap>.desktop`, and launches them with a command of the form `env BAMF_DESKTOP_FILE_HINT=<path> /snap/bin/<name> %U` (these strings were read from Debian's `snapd` 2.68.3 package). snapd's own desktop-entry code expands the file-name fields of `Exec` in `ExpandExec`. Add this directory to the search path when it exists.

**Which entries to show.**

- Only entries of type `Application`.
- `Hidden=true` means the entry is "strictly equivalent to the .desktop file not existing at all": skip it.
- `NoDisplay=true` means "this application exists, but don't display it in the menus": hide it from the TV interface as well.
- `TryExec`: hide the entry when the named program is not available.
- `OnlyShowIn` and `NotShowIn` compare against the desktop names in `$XDG_CURRENT_DESKTOP`. Give the Tenfoot session a desktop name and treat entries restricted to other desktops as hidden.
- `Terminal=true` needs a terminal emulator; on a TV interface such entries are better hidden.
- `DBusActivatable=true`: the specification still expects an `Exec` line, so launching through `Exec` remains correct.

**How to launch.** The `Exec` value is parsed with quoting (double quotes, backslash escapes, `%%` for a literal percent sign), then the field codes are replaced: `%f`, `%F`, `%u`, `%U`, `%i`, `%c` and `%k`. At most one of `%f`, `%u`, `%F` and `%U` may appear, and a code is removed when there is nothing to substitute. Run the program with `Path=` as its working directory. GLib's `gio launch DESKTOP-FILE [FILE-ARG…]` does all of this: "Launch an application from a desktop file, passing optional filename arguments to it."

**Rust crates that parse the format.** `freedesktop-desktop-entry` 0.8.4 (2026-10-19) and `freedesktop_entry_parser` 2.0.1 (2025-10-17) are on crates.io.

### Trade-offs

| Approach | Gains | Costs |
|---|---|---|
| Own implementation | No runtime dependency; identical behaviour in (A) and (B); you control filtering for a TV interface. | The `Exec` parser is where mistakes happen (quoting, escapes, field codes). It has to be tested against real files. |
| `gio launch` | GLib's tested implementation of parsing, terminal handling and activation. | Depends on GLib's tools being installed on the host, which is not guaranteed in (A). |
| A parsing crate | Quick to adopt. | Check field-code handling and whether the crate still receives maintenance. |

### Sources

- Desktop Entry Specification 1.5 (2020-04-27): <https://specifications.freedesktop.org/desktop-entry-spec/latest/>, with the chapters on desktop file IDs (<https://specifications.freedesktop.org/desktop-entry-spec/latest/file-naming.html>), recognised keys (<https://specifications.freedesktop.org/desktop-entry-spec/latest/recognized-keys.html>) and the `Exec` key (<https://specifications.freedesktop.org/desktop-entry-spec/latest/exec-variables.html>).
- GLib source, main branch, December 2026: `gio/gdesktopappinfo.c` (search order, filtering, launch) and `gio/gio-tool-launch.c` (`gio launch`): <https://github.com/GNOME/glib/blob/main/gio/gdesktopappinfo.c> and <https://github.com/GNOME/glib/blob/main/gio/gio-tool-launch.c>
- Flatpak `profile/flatpak.sh`, commit 7f83d9e (2026-12-03): <https://github.com/flatpak/flatpak/blob/main/profile/flatpak.sh>
- snapd `desktop/desktopentry/desktopentry.go`: <https://raw.githubusercontent.com/canonical/snapd/master/desktop/desktopentry/desktopentry.go>
- Debian package `snapd` 2.68.3-3+deb13u1+b7, binary strings (2026-12-09).
- crates.io: <https://crates.io/crates/freedesktop-desktop-entry> and <https://crates.io/crates/freedesktop_entry_parser>

## 7. Is Debian 13 with backports still the right base?

### Recommendation

**Yes, keep Debian 13 with backports, with two adjustments.** First, make backports a choice made per machine at first run, not something enabled on every installation: the stock kernel and Mesa are right for the Wyse 5020 and other older machines, and the backports kernel and Mesa are for recent hardware. Second, budget for building a few pieces yourself (a current labwc, grub-btrfs, controller drivers), because Debian does not package them or packages old versions.

### 7.1 Base fit

**What Debian 13 offers.** Debian 13 was released on 2025-08-09; version 13.8 followed on 2026-11-21. "The Debian 13 life cycle encompasses five years: the initial three years of full Debian support, until August 9th, 2028, and two years of Long Term Support (LTS), until June 30th, 2030." That matches a device expected to run quietly for five years. Debian 13 ships the "6.12 series" kernel. Backports are safe to use selectively: "all backported packages are pinned to priority 100 via `ButAutomaticUpgrades: yes`", so a package installed from backports follows backports updates without pulling the rest of the system forward.

**The alternatives.** Ubuntu's long-term releases "are released every two years and receive 5 years of standard security maintenance", with newer kernels provided through its hardware enablement programme for newer hardware; Ubuntu Pro extends coverage to 15 years. Ubuntu is therefore an equally long-lived base with a newer starting kernel. Fedora's lifecycle page could not be fetched from this environment, so Fedora is not compared in numbers here; it is known for much shorter support windows, which would mean regular upgrades of the appliance rather than quiet running.

**Where Debian 13 falls short, and what to do about it.**

| Shortcoming | Evidence | Response |
|---|---|---|
| The stock kernel and Mesa predate recent hardware. | Kernel 6.12.117 and Mesa 25.0.7 in Debian 13; kernel 7.3.4 and Mesa 26.1.6 in backports. | Install the backports kernel and Mesa only on machines that need them, decided at first run. |
| labwc is very old. | Debian 13 has 0.8.3; upstream is 0.20.3 (2026-10-30). | Build a current labwc into the image. |
| Some needed pieces are not packaged. | grub-btrfs, xpadneo and xone are absent from Debian 13's amd64 package index; mkosi is at 25.3 against upstream 27.1. | Vendor them or build them in the image. |
| Debian's NVIDIA driver series does not cover the newest GPUs. | Debian 13 and backports have driver 550.163.01; its supported-chip list runs from the GeForce GTX 750 to the RTX 4090 and has no RTX 50 series entries. | On such machines offer nouveau, or the driver installed directly from NVIDIA. |

### 7.2 Firmware: what to ship and how big it is

Debian's firmware packages total 1112.8 MiB installed (326.1 MiB of downloads) across 23 packages. That is too much for a small flash drive, and 498 MiB of it, almost half, is for hardware no PC has.

| Set | Packages | Installed | Download |
|---|---:|---:|---:|
| Every firmware package discussed | 23 | 1112.8 MiB | 326.1 MiB |
| Proposed default | 17 | 492.5 MiB | 104.5 MiB |
| Graphics, sound and Bluetooth only (no Wi-Fi) | 10 | 187.9 MiB | 29.1 MiB |
| Left out of the default | 6 | 620.3 MiB | 221.6 MiB |

- **Proposed default (17 packages):** `firmware-linux`, `firmware-misc-nonfree`, `firmware-amd-graphics`, `firmware-intel-graphics`, `firmware-intel-misc`, `firmware-intel-sound`, `firmware-sof-signed`, `bluez-firmware`, `firmware-cirrus`, `wireless-regdb`, and the Wi-Fi packages `firmware-iwlwifi`, `firmware-realtek`, `firmware-brcm80211`, `firmware-atheros`, `firmware-libertas`, `firmware-mediatek`, `firmware-ti-connectivity`.
- **Left out (6 packages, 620.3 MiB):** 498 MiB for Qualcomm SoCs (`firmware-qcom-soc`), Netronome network cards (`firmware-netronome`) and Marvell switch chips (`firmware-marvell-prestera`), and 122 MiB of NVIDIA firmware (`firmware-nvidia-graphics`, `firmware-nvidia-gsp`) that is needed only on machines with an NVIDIA GPU.
- **Sizes of the packages that matter for the target machines:** `firmware-amd-graphics` 89.8 MiB, `firmware-iwlwifi` 111.4 MiB, `firmware-atheros` 95.0 MiB, `firmware-mediatek` 45.2 MiB, `firmware-sof-signed` 34.2 MiB, `firmware-intel-graphics` 28.3 MiB, `firmware-intel-misc` 13.2 MiB, `firmware-misc-nonfree` 12.9 MiB, `firmware-brcm80211` 17.9 MiB, `firmware-realtek` 18.7 MiB, `firmware-libertas` 11.1 MiB, `firmware-ti-connectivity` 5.2 MiB, `firmware-intel-sound` 4.3 MiB, `firmware-cirrus` 4.5 MiB, `bluez-firmware` 0.3 MiB, `wireless-regdb` 0.04 MiB.
- **A dedicated image for the Wyse 5020**, which has no Wi-Fi, can leave out the Wi-Fi packages and ship 187.9 MiB of firmware.

**Do not trim firmware by chip.** The Wyse 5020's GPU needs 13 files totalling 0.14 MiB inside `firmware-amd-graphics`; the package is large because of firmware for many other GPU generations. Leaving out whole packages is what saves space.

**Newer Wi-Fi hardware needs the backports firmware.** Backports has firmware version 20260916-1~bpo13+1 against 20250410-2 in Debian 13. It is larger: `firmware-iwlwifi` grows from 111.4 MiB to 188.9 MiB installed.

**Two details that matter for laptops.** Intel Bluetooth firmware (`ibt-*`) ships in `firmware-iwlwifi`, not in `firmware-intel-misc`, so a laptop with an Intel Wi-Fi and Bluetooth chip needs `firmware-iwlwifi` even on Ethernet. The same package contains the `iwlwifi-QuZ-a0-hr-b0` firmware used by the Wi-Fi 6 AX201 of a 2021 laptop such as the Latitude 7420.

The full table with versions, backports versions and the contents of each package is in [tenfoot-packages.md](tenfoot-packages.md), sections 1 to 3.

### 7.3 DKMS drivers

**Realtek USB Wi-Fi adapters: no DKMS needed on Debian 13.** The maintainers of the out-of-tree drivers for RTL8811CU, RTL8821CU, RTL8812BU and RTL8822BU chips now say so themselves. For the 8821CU family: "an updated standards compliant (mac80211), in-kernel driver … is available and as of kernel 6.12 is of good quality. If your distro uses kernel 6.12 or later, there is no need to install this driver. The in-kernel driver is part of the rtw88 series of drivers." The 88x2bu driver carries the same notice. The out-of-tree driver "will no longer get API related updates beyond kernel 6.14".

**Broadcom `wl` is a risk.** Debian has `broadcom-sta-dkms` 6.30.223.271-26 in `non-free`. It is a proprietary driver that must be compiled against each new kernel, and user reports describe build failures on recent kernels (seen in search results only). The kernel's own Broadcom drivers, `brcmsmac` ("Broadcom IEEE 802.11n PCIe SoftMAC WLAN driver") and `b43` ("Broadcom 43xx wireless support"), cover many older chips with the firmware in `firmware-brcm80211`.

**Recommendation.** Do not put DKMS drivers in the base image. Offer them as an optional step for a machine whose Wi-Fi hardware is identified and not covered by in-kernel drivers. That step needs `dkms` and the kernel headers (70.5 MiB installed together) and a compiler on the device, and it repeats after every kernel update. With Secure Boot enabled, the built module must be signed or the user must enroll a signing key.

### 7.4 Remotes and controllers

**Built into Debian's kernel, with nothing to install.** Debian's kernel configuration enables the `xpad` driver (Xbox 360 and Xbox One controllers on USB), `hid-sony` (DualShock), `hid-playstation` (DualSense), `hid-nintendo` (Switch Pro and Wii U), `hid-steam` (Steam Controller), `hid-wiimote`, `hid-uclogic` and `hid-mayflash` (tablet and arcade-stick controllers), and `hid-logitech-hidpp`. These options are present in both the stock and the backports kernels. The kernel's gamepad documentation notes that the special button of a controller, for example the Xbox, PlayStation or Nintendo home button, is reported as `BTN_MODE`.

**Not in Debian: two optional drivers for Xbox controllers.**

- **xpadneo** handles Xbox One and Series X|S controllers over Bluetooth, which the kernel's `xpad` driver does not do. Its README states that it "does only support the connection via Bluetooth as yet". It is installed with DKMS.
- **xone** handles Xbox One and Series X|S accessories over USB and the wireless dongle through Microsoft's protocol, as "a modern replacement for `xpad`". Its prerequisites are "Linux (kernel 5.13+ and headers), DKMS, curl (for firmware download), cabextract (for firmware extraction)".

**HDMI-CEC.** `libcec` "provides support for Pulse-Eight's USB-CEC adapter and other CEC capable hardware, like the Raspberry Pi"; its list also includes Pulse-Eight adapters for Intel NUCs and NXP TDA995x controllers. The Debian packages are small: `libcec7` is 0.75 MiB and `cec-utils` 0.10 MiB. Ship them by default, and tell the user that CEC needs an adapter or a machine with a supported controller; I found no evidence that the Radeon HD 8330E offers CEC.

**USB and Bluetooth remotes, and air mice.** Most of them appear as ordinary USB keyboards and mice, so no driver is needed. Their Home key arrives as a keyboard key, which Tenfoot can handle like any other key or through a compositor key binding. Infrared receivers handled by the kernel's remote-control subsystem need key maps loaded with `ir-keytable` (0.50 MiB in Debian), which is worth adding as an optional package.

### 7.5 2-in-1 devices and touch

**No backports needed for the basics.** Debian's kernel configuration includes touch-screen and pen support (`HID_MULTITOUCH`, `HID_WACOM`, `I2C_HID_ACPI`), the sensor hub and orientation sensors used by convertibles (`HID_SENSOR_HUB`, `HID_SENSOR_ACCEL_3D`, `HID_SENSOR_DEVICE_ROTATION`), and the tablet-mode and laptop buttons of Intel-based convertibles (`INTEL_VBTN`, `INTEL_HID_EVENT`). All are present in both the stock and the backports kernel.

**Automatic rotation has to be added.** labwc can rotate an output (`wlr-randr` is in Debian), but it does not rotate by itself, and it does not expose a tablet-mode signal. A bug where stylus input did not follow the rotation was fixed upstream in 2024 (issue #1990). The practical route is a small helper: `iio-sensor-proxy` (0.13 MiB in Debian) publishes the `AccelerometerOrientation` property on D-Bus under the name `net.hadess.SensorProxy`; the helper watches it and calls `wlr-randr`. The tablet-mode switch is not published by `iio-sensor-proxy` (its 3.9 source has no such property), so the helper has to read that switch from the input device.

**Sound on a Tiger Lake laptop.** The kernel has the Sound Open Firmware driver for Tiger Lake enabled (`SND_SOC_SOF_INTEL_TGL=m`). The firmware is in `firmware-sof-signed` (34.2 MiB installed), together with the topology files the driver loads, and `alsa-ucm-conf` supplies the machine-specific configuration.

**Wi-Fi 6 and Bluetooth on a Tiger Lake laptop.** The kernel enables `iwlwifi` and `btusb` with Intel Bluetooth support. The firmware for the AX201 and the matching Bluetooth chip is in Debian 13's `firmware-iwlwifi`, as described in section 7.2.

### 7.6 NVIDIA: nouveau or the proprietary driver

**Default: nouveau.** Debian's kernel builds nouveau as a module and enables its GSP code path by default ("Use GSP firmware for Turing/Ampere (needs firmware installed)"). That firmware is in `firmware-nvidia-graphics` (63.1 MiB installed), so install this package only when an NVIDIA GPU is present.

**Optional: the proprietary driver, offered on a driver screen.** Debian 13 has driver 550.163.01 in `non-free`, in two forms:

| Form | Packages | Installed size |
|---|---|---:|
| Proprietary kernel module | `nvidia-driver`, `nvidia-driver-libs`, `nvidia-kernel-dkms`, `nvidia-vaapi-driver`, `firmware-nvidia-graphics` | 134.3 MiB |
| Open kernel modules | `nvidia-open-kernel-dkms`, `firmware-nvidia-gsp` | 298.7 MiB |

Both are compiled on the device with DKMS, so they need the kernel headers and a compiler, and they need signing or disabled Secure Boot. Debian ships `nvidia-detect` (0.24 MiB) to identify the card. A driver screen in the style of Linux Mint's Driver Manager fits the first-run check well: default to nouveau, and offer the proprietary driver when the card is on the supported list.

### 7.7 Video decoding on other hardware

| Hardware | Package | Size | Notes |
|---|---|---:|---|
| Intel Broadwell and newer | `intel-media-va-driver-non-free` | 39.5 MiB | The "Full Feature Build" of Intel's media driver. Its supported platforms run from Broadwell to Tiger Lake, Meteor Lake and newer. |
| Intel older generations | `i965-va-driver` | 1.7 MiB | Covers Iron Lake to Cannon Lake. It overlaps with the driver above on Broadwell to Coffee Lake. |
| AMD GCN and newer | `mesa-va-drivers` | 0.05 MiB | Depends on Mesa's Gallium driver. Decoding depends on the GPU's video block: the HD 8330E decodes H.264 only. |
| NVIDIA, proprietary driver | `nvidia-vaapi-driver` | in the table above | "Hardware decoding only, encoding is not supported." It requires the kernel parameter `nvidia-drm.modeset=1`, and its EGL backend is broken on driver versions 525 and later, so the direct backend is used. |

For Intel, the simplest rule for the first-run check is to install both Intel drivers (41.2 MiB together) and confirm with `vainfo` which one works on the machine.

### 7.8 Suggested package lists

**Default image.** The base set of 70 packages (303.4 MiB installed; kernel, boot and storage tools including btrfs and snapper, networking, PipeWire sound, labwc, Xwayland and the X11 fallback, portals) plus the 17 default firmware packages (492.5 MiB), the two Intel video drivers (41.2 MiB), Mesa's VA-API driver, PipeWire, `libcec7` and `cec-utils` (0.9 MiB), `iio-sensor-proxy` and `wlr-randr`.

**Optional, chosen at first run:**

- Backports kernel and Mesa, for recent hardware.
- `firmware-nvidia-graphics` for NVIDIA GPUs; the proprietary NVIDIA driver on request (134.3 MiB).
- `ir-keytable` for infrared receivers (0.50 MiB).
- DKMS with kernel headers (70.5 MiB) plus `broadcom-sta-dkms` for old Broadcom Wi-Fi chips.
- xpadneo and xone, built from source, for Xbox controllers over Bluetooth or with the wireless dongle.
- `flatpak` (8.2 MiB) and `snapd` (70.0 MiB) if apps in those formats should be available: together 78.9 MiB with their dependencies in the set.
- Diagnostics tools (4.9 MiB): `mesa-utils`, `libinput-tools`, `evtest` and others.
- CJK fonts (`fonts-noto-cjk`, 89.1 MiB) for Chinese, Japanese and Korean users.

These sums cover the named packages only; a real installation also pulls in their dependencies. The complete lists with every package and size are in [tenfoot-packages.md](tenfoot-packages.md), sections 4 to 7.

### Sources

- Debian 13 release information (release dates, support until 2028-08-09 and 2030-06-30): <https://www.debian.org/releases/trixie/>
- Debian 13 release notes ("Linux kernel: 6.12 series"): <https://www.debian.org/releases/stable/release-notes/whats-new.en.html>
- Debian backports instructions (priority 100, `ButAutomaticUpgrades: yes`): <https://backports.debian.org/Instructions/>
- Ubuntu release cycle (LTS cadence and support): <https://ubuntu.com/about/release-cycle>
- Ubuntu hardware enablement stacks: <https://wiki.ubuntu.com/Kernel/LTSEnablementStack>
- Debian kernel configuration, from the packages `linux-config-6.12` (6.12.117-1) and `linux-config-7.3` (7.3.4-1~bpo13+1).
- Debian 13 firmware packages, unpacked from the `.deb` files of version 20250410-2 and measured file by file (2026-12-09).
- RTL8821CU driver README: <https://github.com/morrownr/8821cu-20210916>
- RTL88x2BU driver README: <https://raw.githubusercontent.com/morrownr/88x2bu-20210702/main/README.md>
- Linux 6.12, Broadcom Wi-Fi driver configuration: <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/net/wireless/broadcom/brcm80211/Kconfig> and <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/net/wireless/broadcom/b43/Kconfig>
- Linux 6.12, gamepad documentation: <https://raw.githubusercontent.com/torvalds/linux/v6.12/Documentation/input/gamepad.rst>
- xpadneo repository, commit 853c3b8 (2026-12-08): <https://github.com/atar-axis/xpadneo>
- xone repository, commit 3484f60 (2025-12-21): <https://github.com/medusalix/xone>
- libcec README: <https://github.com/Pulse-Eight/libcec/blob/master/README.md>
- iio-sensor-proxy source package 3.9 (D-Bus interface): <https://deb.debian.org/debian/pool/main/i/iio-sensor-proxy/>
- labwc issue #1990: <https://github.com/labwc/labwc/issues/1990>
- Linux 6.12, nouveau driver configuration (GSP default): <https://raw.githubusercontent.com/torvalds/linux/v6.12/drivers/gpu/drm/nouveau/Kconfig>
- NVIDIA 550.163.01 supported chips list: <https://download.nvidia.com/XFree86/Linux-x86_64/550.163.01/README/supportedchips.html>
- Intel media driver README: <https://github.com/intel/media-driver>
- Intel VA-API driver (i965) README: <https://github.com/intel/intel-vaapi-driver>
- nvidia-vaapi-driver README: <https://github.com/elFarto/nvidia-vaapi-driver>
- Debian 13 package index, 2026-12-09, for every version and size quoted in this section.

## What was not verified

- **No hardware testing.** The HDMI audio, CEC, rotation and VA-API statements describe what the source code and documentation say; each needs a test on the real machine.
- **Pages that could not be opened.** Phoronix articles (search headlines only), packages.debian.org (package data taken from the package indexes instead), the Fedora lifecycle page (not compared numerically), gnu.org (licence text taken from the local Debian copy).
- **Search-result snippets used with that label.** The Flatpak issue on udev rules, the Batocera report on missing HDMI audio, and user reports of `broadcom-sta-dkms` build failures.
- **Background knowledge, not sourced here.** Fedora's shorter support windows; the need to sign DKMS modules under Secure Boot; Wayland's lack of a general global-hotkey interface for ordinary applications.
- **Untested examples.** The configuration sketches in the companion file are written from the documentation cited above and have not been run.

## Suggested next steps

1. Decide the licence for the appliance image (GPLv3 is the safe choice) and state it in the repository.
2. Build labwc 0.20.x and try the Home key against a full-screen game that inhibits shortcuts.
3. On the Wyse 5020, test with the stock kernel: HDMI audio, H.264 decoding with `vainfo`, and Steam or a browser opening a second window.
4. Write the debos recipe with a snapshot-pinned package list, and add snapper and a fixed grub-btrfs.
5. Produce the AppImage for the desktop build and test it on GNOME and on a wlroots desktop.
