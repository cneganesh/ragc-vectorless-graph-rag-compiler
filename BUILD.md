# Build Instructions for ragc

## Quick Start (Recommended)

The easiest way to build is using Docker:

```bash
docker run --rm -v "$(pwd):/workspace" rust:latest bash -c "cd /workspace && cargo build --release"
```

## Windows Setup (Native)

### Option 1: Install MSYS2 (provides dlltool)

1. Download and install MSYS2: https://www.msys2.org/
2. Open MSYS2 terminal and run:
   ```bash
   pacman -S mingw-w64-x86_64-gcc mingw-w64-x86_64-cmake
   ```
3. Add to PATH: `C:\msys64\mingw64\bin`
4. Install Rust via rustup if not already done
5. Build: `cargo build --release`

### Option 2: Use WSL

```bash
wsl --install
# Then in WSL:
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cd /mnt/c/Users/nanjundeswara.chedde/Documents/claude-code-workspace
cargo build --release
```

### Option 3: Use a GitHub Codespace or devcontainer

See `.devcontainer/devcontainer.json` for configuration.

## Build Environment Requirements

- **Rust toolchain:** stable-x86_64-pc-windows-gnu
- **dlltool:** Part of MinGW-w64
- **CMake:** Required by some dependencies

## Known Issues

### dlltool Missing

Error: `error calling dlltool 'dlltool.exe': program not found`

Solution: Install MSYS2 or use WSL as shown above.

### Visual Studio Build Tools

Error: `link.exe` not found on MSVC toolchain

Solution: Use GNU toolchain or install Visual Studio Build Tools with C++ workload.

## Dependencies

The project uses these crates:
- `clap` - CLI argument parsing
- `serde`/`serde_yaml` - Schema parsing (may need manual YAML parser if build issues persist)
- `petgraph` - Graph data structures
- `sled` - Embedded database (deferred to Phase 1)
- `blake3` - Hashing (deferred to Phase 1)
- `unicode-segmentation` - Unicode token boundaries

## Build Commands

```bash
# Debug build (fastest for development)
cargo build

# Release build (optimized)
cargo build --release

# Run tests
cargo test

# Run the CLI
cargo run -- compile --input ./docs --schema schema.yaml --out ./workspace.rag
```