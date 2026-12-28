//! Files that the Finder hands over: a double click on a project, or one dropped on the icon.
//! macOS asks the running program to open them instead of starting it with their names.

use eframe::egui::Context;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{ffi, msg_send, sel, MainThreadMarker};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSArray, NSURL};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WINDOW: OnceLock<Context> = OnceLock::new();

/// Runs the program with an ear for files. The first one can arrive before there is a window, so
/// the ear has to be there before the event loop starts.
pub fn run(options: eframe::NativeOptions, create: eframe::AppCreator<'_>) -> eframe::Result {
    let events = winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    listen();
    let mut app = eframe::create_native(crate::brand::NAME, options, create, &events);
    events.run_app(&mut app)?;
    Ok(())
}

/// Adds `application:openURLs:` to the object that the window library lets the system talk to.
fn listen() {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    // SAFETY: the method has the signature that its type text says, the class lives as long as the
    // program, and all of this runs on the main thread before any event is handled.
    unsafe {
        let ear: Option<Retained<AnyObject>> = msg_send![&*app, delegate];
        let Some(ear) = ear else { return };
        let class: *const AnyClass = ear.class();
        let method: unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>) = open_urls;
        let method = std::mem::transmute::<unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>), Imp>(method);
        ffi::class_addMethod(class.cast_mut(), sel!(application:openURLs:), method, c"v@:@@".as_ptr());
        // The system looks at what its delegate can do only when it is set.
        let nobody: Option<&AnyObject> = None;
        let () = msg_send![&*app, setDelegate: nobody];
        let () = msg_send![&*app, setDelegate: &*ear];
    }
}

unsafe extern "C-unwind" fn open_urls(_: &AnyObject, _: Sel, _: &AnyObject, urls: &NSArray<NSURL>) {
    let paths: Vec<PathBuf> = urls.iter().filter_map(|u| u.path()).map(|p| PathBuf::from(p.to_string())).collect();
    if let Ok(mut w) = WAITING.lock() {
        w.extend(paths);
    }
    if let Some(c) = WINDOW.get() {
        c.request_repaint();
    }
}

/// Files that arrived since the last look.
pub fn arrived(ctx: &Context) -> Vec<PathBuf> {
    let _ = WINDOW.set(ctx.clone());
    WAITING.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default()
}
