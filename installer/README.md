# Tenfoot installer

One per-user NSIS installer for the launcher and the daemon (plan-amendments, "Installer"). No admin
rights are needed. Built on the Windows laptop, never on the Wyse.

## Build

1. Prepare the stage folder `dist\tenfoot\` (the dist step, see "Stage folder").
2. Install NSIS 3.08 or newer once (`winget install NSIS.NSIS`, or https://nsis.sourceforge.io).
3. Run:

   ```
   powershell -NoProfile -ExecutionPolicy Bypass -File installer\build.ps1 -Version 0.1.0
   ```

   `-DryRun` checks everything and prints the `makensis` command without building. The result is
   `dist\Tenfoot-Setup-<version>.exe`.

### Signing

The build signs only when a code-signing certificate is configured:

| Variable | Meaning |
|---|---|
| `TENFOOT_SIGN_PFX` + `TENFOOT_SIGN_PASSWORD` | a `.pfx` file and its password (the password stays in the environment) |
| `TENFOOT_SIGN_THUMBPRINT` | or: a certificate in the user's certificate store |
| `TENFOOT_SIGN_TIMESTAMP` | optional timestamp server (default `http://timestamp.digicert.com`) |

`signtool.exe` (Windows SDK) signs `tenfoot.exe`, `launcherd.exe` and `launcherctl.exe`, then the
uninstaller and the installer (NSIS `!uninstfinalize` and `!finalize`). Without a certificate the build
prints **Signing: OFF … UNSIGNED** and Windows SmartScreen warns when the installer is run.

## Stage folder

| Path in `dist\tenfoot\` | From |
|---|---|
| `tenfoot.exe` | the Tauri launcher window (`launcher/src-tauri`, release build) |
| `launcherd.exe`, `launcherctl.exe` | `cargo build --release -p launcherd` |
| `setup\*.ps1`, `setup\SetupCommon.psm1` | `scripts\setup\` (the component installers the daemon runs) |
| `resources\icons\*.svg` | `resources\icons\` (the bundled tile icons, found next to `launcherd.exe`) |

`npm run dist` builds and fills it.

## What it does

**Install** (`%LOCALAPPDATA%\Programs\Tenfoot`):
- stops a running Tenfoot (updates), copies the files, writes the uninstall entry
  (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Tenfoot`) and a Start menu shortcut;
- installs the WebView2 Runtime with `setup\Install-WebView2.ps1` if it is missing, because the setup
  wizard draws with it;
- on the last page, "Start Tenfoot setup now" runs `launcherd.exe --setup`, which starts the launcher
  window with the setup wizard. A silent install (`/S`) does not start it.

**Uninstall** (`Uninstall Tenfoot.exe`, or `/S` for silent), in this order:
1. `launcherctl shell off` and `launcherctl autolaunch off`;
2. a safety net for a broken daemon: removes this user's Winlogon `Shell` value, `Run` entries and
   scheduled tasks that still point into the install folder (Explorer comes back at the next sign-in;
   acceptance test T22). Shell Launcher, where the edition has it, needs an administrator; the
   uninstaller says so if `launcherctl` could not confirm;
3. stops `launcherd.exe` and `tenfoot.exe`, removes the files, the shortcut and the registry entries;
4. asks whether to delete the settings, apps and sign-ins in `%APPDATA%\tv-launcher` (kept by default
   and always kept in silent mode).

The uninstaller refuses to delete a folder whose name is not `Tenfoot`.

## Needs a device test

- T21: install on a fresh account, run the wizard, skip two steps, restart halfway.
- T22: uninstall with shell mode and autolaunch on, sign out and in: Explorer is back, nothing starts.
- WebView2 install from the installer on Tiny10 without WebView2.
- Signed build: SmartScreen and the signature on the uninstaller.
