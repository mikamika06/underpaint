use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

pub fn run(url: &str, title: &str, on_close: Box<dyn Fn()>) -> Result<(), String> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .map_err(|e| format!("could not open a window: {}", e))?;
    let builder = WebViewBuilder::new().with_url(url);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let webview = builder.build(&window).map_err(|e| format!("could not start the web view: {}", e))?;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().ok_or("the window has no GTK box")?;
        builder.build_gtk(vbox).map_err(|e| format!("could not start the web view: {}", e))?
    };
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _ = &webview;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            on_close();
            *control_flow = ControlFlow::Exit;
        }
    });
}
