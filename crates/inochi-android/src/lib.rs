pub mod app;
pub mod jni_bridge;
pub mod state;
pub mod ui;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    use winit::event_loop::EventLoop;
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("InochiCreator"),
    );

    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("Failed to build Android EventLoop");

    let mut inochi_app = app::InochiApp::default();
    if let Err(e) = event_loop.run_app(&mut inochi_app) {
        log::error!("EventLoop exited with error: {e}");
    }
}
