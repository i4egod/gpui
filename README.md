# GPUI WebAssembly Counter

Простой счётчик с двумя кнопками (**Decrease** и **Increase**), написанный на **Rust** и **GPUI** (`gpui 0.3.0`) с компиляцией в **WebAssembly** (`wasm32-unknown-unknown`, однопоточный режим на стабильном Rust, совместимый с GitHub Pages без COOP/COEP заголовков).

## Локальный запуск (WebAssembly)

Установите цель `wasm32-unknown-unknown` и [Trunk](https://trunkrs.dev/):

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve
```

Откройте http://127.0.0.1:8080 в браузере с поддержкой WebGPU или WebGL2.

## Сборка для продакшена

```bash
trunk build --release
```

Готовые статические файлы появятся в директории `dist/`.

## Деплой на GitHub Pages

Workflow [`.github/workflows/pages.yml`](.github/workflows/pages.yml) автоматически собирает WASM-бандл и публикует его в GitHub Pages при каждом пуше в ветку `main`.
