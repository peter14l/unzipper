# Unzipper

A lightweight, cross-platform Rust desktop application that automatically unzips `.zip` files when they land in your Downloads folder — just like macOS does natively.

## Features

- **Auto-unzip**: Watches your Downloads folder and extracts any `.zip` file automatically
- **Modern, minimal UI**: Clean dark-themed interface built with [Iced](https://iced.rs)
- **Recent extractions log**: See a history of all extracted archives with timestamps
- **Cross-platform**: Runs on Linux and Windows
- **Lightweight**: Small binary, no runtime dependencies beyond the OS
- **Toggle on/off**: Enable or disable auto-unzip at any time

## How It Works

1. Launch Unzipper
2. Toggle "Auto-unzip" on
3. Download any `.zip` file to your Downloads folder
4. Unzipper detects it and extracts it into a folder with the same name (without `.zip`)
5. The extraction appears in the recent extractions list

## Installation

### Pre-built Binaries

Download the latest release from the [Releases page](https://github.com/YOUR_USERNAME/unzipper/releases).

#### Windows

1. Download `unzipper-setup.exe` (installer) or `unzipper.msi`
2. Run the installer
3. Launch Unzipper from the Start menu

#### Linux

**Debian/Ubuntu:**
```bash
sudo dpkg -i unzipper_*.deb
```

**Fedora/RHEL:**
```bash
sudo rpm -i unzipper-*.rpm
```

**Generic (tar.gz):**
```bash
tar xzf unzipper-*.tar.gz
sudo mv unzipper /usr/local/bin/
```

### Build from Source

**Prerequisites:**
- Rust 1.99+ (edition 2024)
- Platform-specific dependencies:
  - **Linux**: `libx11-dev libxcursor-dev libxi-dev libxkbcommon-dev`
  - **Windows**: MSVC build tools

```bash
git clone https://github.com/YOUR_USERNAME/unzipper.git
cd unzipper
cargo build --release
```

The binary will be at `target/release/unzipper`.

## Usage

1. Launch the app
2. Toggle **Auto-unzip** on
3. Download `.zip` files to your Downloads folder
4. They'll be extracted automatically

The Downloads folder is detected automatically:
- **Linux**: `~/Downloads`
- **Windows**: `%USERPROFILE%\Downloads`

## Architecture

- **Rust** with [Iced](https://iced.rs) for the GUI
- **notify** crate for cross-platform file system watching
- **zip** crate for archive extraction
- **directories** crate for OS-specific path detection
- **chrono** for timestamps
- **futures** for async stream handling

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Submit a pull request

## License

MIT
