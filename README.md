# Advent of Code 2026

## Prerequisites (Windows)

- Visual Studio 2022 (or the Build Tools) with **Desktop development with C++**
- Rust via rustup. This project pins the MSVC toolchain in `rust-toolchain.toml`.
- VS Code extensions: **rust-analyzer**, **C/C++** (`ms-vscode.cpptools`, provides the debugger)
- A GPU driver with OpenGL 3.3+

## Run

```
cargo run -p day01
```

In VS Code, press **F5** and pick an app to debug it, or click "Debug" above `fn main`.

Every app: **Esc** quits, **F12** saves a screenshot to `screenshots/`.
`DEMO_SCREENSHOT=out.png[:frame]` saves that frame (default 60) and exits, which is handy for checks.

## License

The code is licensed under the MIT License (see [LICENSE](LICENSE)).
The DejaVu Sans font in `assets/fonts/` is covered by its own license, see
[LICENSE-DejaVu.txt](assets/fonts/LICENSE-DejaVu.txt).
