# GPUI WebAssembly Counter, Weather & WebSocket Demo

A lightweight Rust + **GPUI** (`gpui 0.3.0`) WebAssembly app (`wasm32-unknown-unknown`, single-threaded web build on stable Rust — compatible with GitHub Pages without COOP/COEP headers) featuring:

- **Counter**: Interactive `- Decrease` and `+ Increase` buttons with dynamic color feedback.
- **Weather API Client**: Fetches live current weather (temperature, condition, wind speed, humidity, and observation time) from the public [Open-Meteo API](https://open-meteo.com/) on button click using GPUI's `gpui_platform_web::FetchHttpClient`.
- **WebSocket Echo Client**: Connects to `wss://echo.websocket.org` via `web_sys::WebSocket`, sends a test message containing the current counter value, and displays the echoed response with round-trip latency.
- **SCADA / HMI Valve Mimic**: Vector P&ID schematic of a process valve (two opposing triangles with connected pipes rendered via GPUI `canvas` + `PathBuilder`), a live `STATUS` panel (`OPEN` green / `CLOSED` red), and an anchored **Open** / **Close** command popup opened by clicking the valve.
- **SCADA / HMI Control Valve (0–100%)**: Modulating control valve schematic with diaphragm actuator, `STATUS` percentage readout (`0%` red / `1–99%` yellow / `100%` green), and an anchored numeric keypad popup (`deferred` + `anchored`) opened by clicking the valve.
- **Mnemoscheme Screen**: Dedicated view accessible via the link on the main screen containing only the 1 valve (`FV-101`) and 1 control valve (`CV-102`) with their interactive popups.
- **Mnemoscheme #2 — Process Loop (`src/mnemoscheme_process.rs`)**: Standalone GPUI view rendering a unified SCADA P&ID pipeline (`TK-201` Storage Tank -> `P-201` Feed Pump -> `XV-201` Isolation Valve -> `CV-202` Control Valve) with live pressure/flow telemetry, dynamic pipeline flow coloring, equipment faceplates, and an `E-STOP` control.
- **Reusable Components (`src/Components/Valves/`)**: Bare, pipe-free GPUI entities — [`Valve`](src/Components/Valves/valve.rs) (isolation valve with command-colored rectangular actuator and anchored Open/Close popup) and [`ControlValve`](src/Components/Valves/control_valve.rs) (modulating valve with separate `setpoint` and `status` fields, dome/body color feedback, and anchored numeric keypad popup).
- **Mnemoscheme #3 — Test (`src/Screens/test.rs`)**: Minimal component emulator playground containing only a reusable `Valve` (`V-101`) and `ControlValve` (`CV-102`) with simulated actuator travel from setpoint to status.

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
