# LucyOS - LFS/BLFS Package Builder

A Rust-based tool for building Linux From Scratch (LFS) and Beyond LFS (BLFS) packages with automatic dependency resolution.

## Features

- **Automatic dependency resolution** - Fetches and resolves BLFS dependencies
- **Topological sorting** - Correct build order for dependencies
- **Stage3 tarball creation** - Create Gentoo-style stage3 archives
- **Shell completion** - Built-in completion for bash, zsh, fish, and more
- **Interactive setup** - ncurses-based configuration
- **Parallel builds** - Multi-core build support

## Installation

```bash
cargo build --release
sudo cp target/release/lucyos /usr/local/bin/

# Install shell completion
lucyos completion --shell bash > ~/.local/share/bash-completion/completions/lucyos
```

## Quick Start

### 1. Initialize a project

```bash
lucyos init --directory ~/my-lfs
cd ~/my-lfs
```

### 2. Generate package scripts

```bash
lucyos generate
```

### 3. Resolve dependencies for a package

```bash
# Resolve Firefox dependencies
lucyos resolve --url xsoft/firefox.html

# This will create a dependency list at ~/LucyOS/build/dependencies.txt
```

### 4. Build packages

```bash
# Build all packages
lucyos build --stage all --jobs 8

# Build and create stage3 tarball
lucyos build --stage all --jobs 8 --stage3
```

## Commands

### `lucyos init`
Initialize a new LucyOS project.

```bash
lucyos init --directory /path/to/project
```

### `lucyos generate`
Generate build scripts for all LFS packages.

```bash
lucyos generate
```

### `lucyos resolve`
Resolve dependencies for BLFS packages.

```bash
# Basic usage
lucyos resolve --url xsoft/firefox.html

# With custom options
lucyos resolve --url xsoft/firefox.html \
  --dir /custom/build \
  --jobs 8 \
  --include-optional
```

### `lucyos build`
Build LFS/BLFS packages.

```bash
# Build specific stage
lucyos build --stage cross --jobs 4
lucyos build --stage temp --jobs 4
lucyos build --stage chroot --jobs 4
lucyos build --stage final --jobs 4

# Build all stages
lucyos build --stage all --jobs 8

# Build with stage3 tarball
lucyos build --stage all --jobs 8 --stage3
```

### `lucyos stage3`
Create a stage3 tarball from generated packages.

```bash
lucyos stage3
```

### `lucyos completion`
Generate shell completion scripts.

```bash
# Bash
lucyos completion --shell bash > ~/.local/share/bash-completion/completions/lucyos

# Zsh
lucyos completion --shell zsh > ~/.zsh/completion/_lucyos

# Fish
lucyos completion --shell fish > ~/.config/fish/completions/lucyos.fish
```

## Dependency Resolution

LucyOS can automatically resolve dependencies from BLFS:

- Fetches package pages from linuxfromscratch.org
- Parses required and recommended dependencies
- Recursively resolves all dependencies
- Produces a topologically sorted build order
- Detects circular dependencies

### Example: Building Firefox

```bash
# 1. Resolve dependencies
lucyos resolve --url xsoft/firefox.html

# Output:
# === Build Order ===
# Total packages to build: 50
#   1. x/startup-notification
#   2. multimedia/libaom
#   3. multimedia/dav1d
#   ...

# 2. The dependency list is saved to ~/LucyOS/build/dependencies.txt

# 3. Generate build scripts for resolved packages
# (You would need to integrate this with your build system)

# 4. Build
lucyos build --stage all --stage3
```

## Build Stages

Following the LFS book structure:

1. **cross** - Cross toolchain (binutils, gcc, glibc)
2. **temp** - Temporary tools (bash, coreutils, etc.)
3. **chroot** - Chroot environment setup
4. **final** - Final system build

## Stage3 Tarball

Create a Gentoo-style stage3 tarball:

```bash
# During build
lucyos build --stage final --stage3

# Or separately
lucyos stage3
```

The tarball includes:
- Complete root filesystem
- All built packages
- Proper directory structure
- Excludes virtual filesystems (proc, sys, dev, etc.)

## Configuration

Build configuration is stored in `BuildConfig`:

```rust
build_dir: $HOME/LucyOS/build
rootfs: $build_dir/rootfs
sources: $build_dir/sources
logs: $build_dir/logs
lfs: $build_dir/lfs
jobs: 4
```

## Project Structure

```
lucyos/
├── src/
│   ├── commands/         # CLI commands
│   │   ├── build.rs      # Build command
│   │   ├── resolve.rs    # Dependency resolution
│   │   ├── generate.rs   # Script generation
│   │   └── ...
│   ├── dependency_resolver.rs  # BLFS dependency parser
│   ├── scraper.rs        # HTML scraper
│   ├── parser.rs         # Build script parser
│   └── main.rs           # Entry point
├── output/               # Generated package scripts
├── .github/
│   └── workflows/        # CI/CD workflows
└── Cargo.toml
```

## Development

### Building

```bash
cargo build
cargo build --release
```

### Testing

```bash
cargo test
```

### Linting

```bash
cargo clippy
cargo fmt -- --check
```

## Requirements

- Rust 1.70 or later
- Linux system
- Build essentials (gcc, make, etc.)
- For building packages:
  - Root/sudo access
  - ~20GB disk space for full LFS build
  - Internet connection for downloading sources

## License

MIT License

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `cargo test`
5. Submit a pull request

## Resources

- [Linux From Scratch](https://linuxfromscratch.org/)
- [Beyond Linux From Scratch](https://linuxfromscratch.org/blfs/)
- [Gentoo Stage3](https://wiki.gentoo.org/wiki/Stage_tarball)

## Troubleshooting

### "Output directory not found"
Run `lucyos generate` first to create package scripts.

### "Failed to resolve dependencies"
- Check internet connection
- Verify the BLFS URL is correct
- Some packages may not exist in BLFS

### "Build failed"
- Check build logs in `$build_dir/logs/`
- Ensure you have enough disk space
- Verify all dependencies are installed

### "Permission denied"
Some build operations require root access. Run with sudo or as root.
