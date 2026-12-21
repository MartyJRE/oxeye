## Installing

Pick the file for your system. The builds are not code signed yet, so your OS shows a one-time warning on first start.

| System | Download | Notes |
|---|---|---|
| macOS (Apple silicon and Intel) | `oxeye-*-macos-universal.dmg` | Drag oxeye to Applications. Added a little later than the other files |
| Windows 10/11, 64-bit | `oxeye-*-windows-x64-setup.exe` | Installer with Start menu entry and uninstaller |
| Windows, no install | `oxeye-*-windows-x64.zip` | Unzip and run `oxeye.exe` |
| Linux (Debian/Ubuntu) | `oxeye-*-linux-amd64.deb` | `sudo apt install ./oxeye-*.deb` |
| Linux (any distro) | `oxeye-*-linux-x86_64.AppImage` | `chmod +x` it and run |

### First start on macOS

macOS blocks apps from unidentified developers. Open oxeye once, then go to **System Settings > Privacy & Security** and click **Open Anyway**. If macOS says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/oxeye.app` in a terminal.

For global hotkeys, grant oxeye **Input Monitoring** in System Settings > Privacy & Security. The permission may need to be granted again after an update.

### First start on Windows

SmartScreen shows "Windows protected your PC". Click **More info**, then **Run anyway**.

### Linux

X11 only for now; global hotkeys and window detection don't work under Wayland.

See the [code signing policy and privacy statement](https://github.com/MartyJRE/oxeye#code-signing-policy).

---
