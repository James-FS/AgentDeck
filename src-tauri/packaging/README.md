# Windows packaging

From the repository root, with the frontend dependencies, Rust toolchain, MSVC toolset and Windows SDK already installed:

```powershell
pwsh -NoProfile -File src-tauri/packaging.ps1 -OutputDirectory work/windows-package
```

Each run creates a new build directory under the selected output directory. It embeds the Vite production assets into a Windows x64 Release executable using Cargo's locked offline cache. The build snapshots the backend and writes Cargo artifacts, temporary files and generated Tauri schemas under the selected work directory.

- **Installed:** Run `AgentDeck-Setup.exe` from PowerShell. It copies the embedded executable to `%LOCALAPPDATA%\Programs\AgentDeck\AgentDeck.exe` without elevation. Close AgentDeck before replacing an existing installation. Install to a different absolute directory with `--install-dir`. To uninstall, close AgentDeck and remove its installed executable.
- **Portable:** Extract `AgentDeck-Portable.zip` and open `AgentDeck.exe` from the extracted directory.

Both packages contain the same application binary. The packaging configuration resolves application data to `%LOCALAPPDATA%\AgentDeck-v2\`, regardless of where the binary is placed. Development builds continue to use their development configuration.

The packages are unsigned local artifacts. The installer performs file installation only and does not register a shortcut or Windows uninstall entry. It does not start the application or change startup settings. Windows must already have the Microsoft Edge WebView2 Runtime. No installer or runtime is downloaded during packaging. `artifacts.csv` records byte sizes and SHA-256 values.

## Optional Windows update feed

Set both `AGENTDECK_UPDATE_HOST` (a DNS hostname without scheme or path) and `AGENTDECK_UPDATE_PUBLIC_KEY` (32 raw Ed25519 public key bytes as 64 hex digits) in the build environment. Leaving both unset disables the release feed. The fixture key is rejected. The client requests only HTTPS on port 443 at `/update.json` and `/update.bin`, with redirects, cookies and ambient authentication disabled.

To prepare a later release, increment the application version and package both layouts. Verify the build inputs and installer independently before signing. In a trusted offline signing environment, pipe the Ed25519 PKCS#8 PEM from secure storage into `node src-tauri/packaging/sign-update.mjs BUILD_DIRECTORY NEW_FEED_DIRECTORY`. Set the public key variable to the key trusted by the installed version. Never place the private key in the repository, command arguments, build inputs, logs or output. The tool creates a new directory containing the installer bytes and the signed manifest. It does not publish. The signed message is UTF-8 `AgentDeck/update/v1`, version and lowercase SHA-256 separated by LF without a final newline. A version signed by the existing key can embed the next public key for a planned rotation. A key change needs an explicit rollout plan for clients that skip that version.

Both layouts use the same signed Setup payload beside the current `AgentDeck.exe`. The user confirms before launch and exits the application normally. The update mode waits for that process, verifies the old image and backup, checks the new bytes and version, and requests restart. Keep the adjacent `.previous` backup and installer for investigation if recovery is needed. The version probe does not establish full GUI health. Application-level signatures do not replace Windows code signing. Local acceptance builds have no production feed or publishing credentials.
