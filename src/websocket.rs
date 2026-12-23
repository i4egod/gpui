pub const ECHO_WS_URL: &str = "wss://echo.websocket.org";

#[derive(Clone, Debug)]
pub struct EchoResponse {
    pub sent: String,
    pub echoed: String,
    pub server_banner: Option<String>,
    pub round_trip_ms: u32,
}

#[cfg(target_family = "wasm")]
pub async fn send_echo(payload: String) -> Result<EchoResponse, String> {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    use futures::channel::oneshot;
    use wasm_bindgen::{JsCast as _, closure::Closure};
    use web_sys::{CloseEvent, ErrorEvent, MessageEvent, WebSocket};

    struct WsGuard {
        ws: WebSocket,
        _onopen: Closure<dyn FnMut()>,
        _onmessage: Closure<dyn FnMut(MessageEvent)>,
        _onerror: Closure<dyn FnMut(ErrorEvent)>,
        _onclose: Closure<dyn FnMut(CloseEvent)>,
    }

    impl Drop for WsGuard {
        fn drop(&mut self) {
            self.ws.set_onopen(None);
            self.ws.set_onmessage(None);
            self.ws.set_onerror(None);
            self.ws.set_onclose(None);
            let _ = self.ws.close();
        }
    }

    let ws = WebSocket::new(ECHO_WS_URL)
        .map_err(|err| format!("Failed to open WebSocket: {err:?}"))?;

    let (tx, rx) = oneshot::channel::<Result<EchoResponse, String>>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let sent_at_ms = Rc::new(Cell::new(0.0_f64));
    let server_banner: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let onopen = {
        let ws = ws.clone();
        let tx = Rc::clone(&tx);
        let sent_at_ms = Rc::clone(&sent_at_ms);
        let payload = payload.clone();
        Closure::<dyn FnMut()>::new(move || {
            sent_at_ms.set(js_sys::Date::now());
            if let Err(err) = ws.send_with_str(&payload)
                && let Some(sender) = tx.borrow_mut().take()
            {
                let _ = sender.send(Err(format!("Failed to send message: {err:?}")));
            }
        })
    };

    let onmessage = {
        let tx = Rc::clone(&tx);
        let sent_at_ms = Rc::clone(&sent_at_ms);
        let server_banner = Rc::clone(&server_banner);
        let payload = payload.clone();
        Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let Some(text) = event.data().as_string() else {
                return;
            };

            // echo.websocket.org sends a greeting frame ("Request served by ...") on connect.
            if text != payload && text.starts_with("Request served by ") {
                *server_banner.borrow_mut() = Some(text);
                return;
            }

            let elapsed = (js_sys::Date::now() - sent_at_ms.get()).max(0.0).round() as u32;
            if let Some(sender) = tx.borrow_mut().take() {
                let _ = sender.send(Ok(EchoResponse {
                    sent: payload.clone(),
                    echoed: text,
                    server_banner: server_banner.borrow_mut().take(),
                    round_trip_ms: elapsed,
                }));
            }
        })
    };

    let onerror = {
        let tx = Rc::clone(&tx);
        Closure::<dyn FnMut(ErrorEvent)>::new(move |event: ErrorEvent| {
            if let Some(sender) = tx.borrow_mut().take() {
                let message = event.message();
                let detail = if message.is_empty() {
                    "WebSocket connection error".to_string()
                } else {
                    format!("WebSocket error: {message}")
                };
                let _ = sender.send(Err(detail));
            }
        })
    };

    let onclose = {
        let tx = Rc::clone(&tx);
        Closure::<dyn FnMut(CloseEvent)>::new(move |event: CloseEvent| {
            if let Some(sender) = tx.borrow_mut().take() {
                let _ = sender.send(Err(format!(
                    "WebSocket closed before echo (code {})",
                    event.code()
                )));
            }
        })
    };

    ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
    ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));

    let _guard = WsGuard {
        ws,
        _onopen: onopen,
        _onmessage: onmessage,
        _onerror: onerror,
        _onclose: onclose,
    };

    rx.await
        .map_err(|_| "WebSocket echo task was canceled".to_string())?
}

#[cfg(not(target_family = "wasm"))]
pub async fn send_echo(_payload: String) -> Result<EchoResponse, String> {
    Err("WebSocket echo is supported in the WebAssembly browser build".to_string())
}
