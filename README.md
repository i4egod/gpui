# GPUI WebAssembly Counter

A simple counter app with **Decrease** and **Increase** buttons built with **Rust** and **GPUI** (`gpui 0.3.0`) targeting **WebAssembly** (`wasm32-unknown-unknown`, single-threaded web build on stable Rust — compatible with GitHub Pages without COOP/COEP headers).

## Live Demo

Published via GitHub Pages: https://i4egod.github.io/gpui/

## Local Development (WebAssembly)

Install the `wasm32-unknown-unknown` target and [Trunk](https://trunkrs.dev/):

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve
```

Open http://127.0.0.1:8080 in a browser with WebGPU or WebGL2 support.

## Production Build

```bash
trunk build --release
```

Static output files are generated in `dist/`.

## GitHub Pages Deployment

The [`.github/workflows/pages.yml`](.github/workflows/pages.yml) workflow automatically builds the WebAssembly bundle and deploys `dist/` to GitHub Pages on every push to `main`.
