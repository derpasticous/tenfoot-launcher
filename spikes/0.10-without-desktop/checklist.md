# Spike 0.10: life without the desktop

Goal (plan §8.1, §4.13b): a written list of what fails when Explorer is not the shell, with the launcher's answer for each item.

Steps:
1. `run.cmd check` on the normal desktop (writes a report row).
2. `run.cmd shell-launcher` to see whether this edition has Shell Launcher. Tiny10 most likely does not.
3. `run.cmd shell-on`, then sign out and in. Press **Y** within 30 seconds in the test shell, or Explorer comes back by itself.
4. In the test shell: the check runs by itself; then use the menu to run spike 0.7 (USB), spike 0.5, and the Open-file dialog test.
5. Choose "Restore Explorer and sign out" (or `run.cmd shell-off` from the normal desktop).

Way out at any time: **Ctrl+Alt+Del > Task Manager > File > Run new task > explorer.exe**, then `run.cmd shell-off`.

| Item | Works without Explorer? | What the launcher must do about it | Notes |
|---|---|---|---|
| USB drives are noticed (spike 0.7) | | | |
| USB drives can be made safe to remove | | | |
| Windows Update still installs; restart pending is visible | | | |
| Store / UWP apps start (spike 0.5 with -IncludeStoreApp) | | | |
| Automatic sign-in to the standard account | | | |
| Open and save dialogs | | | |
| Volume, network and power controls | | | |
| Notification-area programs (e.g. Stremio Service) | | | |
| On-screen keyboard (spike 0.9) | | | |
| Ctrl+Alt+Del and Task Manager still work | | | |
| Shell Launcher available on this edition | | | |

**Status:** not run
