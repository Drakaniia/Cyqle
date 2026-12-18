# Installing Cyqle on Android (Sideloading)

Cyqle v1 distributes signed Android APKs directly on GitHub Releases (free-tier distribution, roadmap decision 6).

## Release channels

- **Beta / pre-release tags** (`v1.0.0-beta.1`, etc.): marked as GitHub Pre-releases for early testing.
- **Stable release tags** (`v1.0.0`, etc.): production builds signed with the official Cyqle release key.

## 1. Download

From the GitHub Release page, download both:
- `cyqle-<tag>-android-arm64.apk`
- `SHA256SUMS.txt`

## 2. Verify the SHA-256 checksum

**Linux / macOS:**
```bash
sha256sum -c SHA256SUMS.txt
```

**Windows (PowerShell):**
```powershell
(Get-FileHash .\cyqle-<tag>-android-arm64.apk -Algorithm SHA256).Hash.ToLower()
Get-Content .\SHA256SUMS.txt
```

Confirm the 64-character hex digest matches exactly before installing.

## 3. Install on Android

- **On device:** Tap the downloaded `.apk` file. If prompted, enable **Install unknown apps** for your browser or file manager, then tap **Install**.
- **Via ADB (from a computer):**
  ```bash
  adb install -r cyqle-<tag>-android-arm64.apk
  ```

All official releases use the same signing key, so future updates install directly over existing versions without losing your encrypted local cache.
