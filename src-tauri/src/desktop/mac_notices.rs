//! The macOS notification centre: asking, posting and hearing a click.
// The centre's delegate is an Objective-C class of our own, which Rust counts as unsafe.
#![allow(unsafe_code)]

use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use lemnos_core::Engine;
use lemnos_notices::{Notice, Words};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AllocAnyThread, define_class, msg_send};
use objc2_foundation::{NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use tauri::{AppHandle, Emitter};

use crate::notices::{self, Permission};

/// The centre, which only a bundled app has: without a bundle, asking for it ends the program.
fn centre() -> Option<Retained<UNUserNotificationCenter>> {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|_| UNUserNotificationCenter::currentNotificationCenter())
}

/// The app, once it is there; a click may come first.
static APP: OnceLock<AppHandle> = OnceLock::new();

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this one has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "LemnosNoticeDelegate"]
    struct Delegate;

    // SAFETY: it adds nothing to the protocol.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are those of the protocol.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        // Also while Lemnos is in front: the chat on screen is never posted to begin with.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _centre: &UNUserNotificationCenter,
            _notification: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        // A click. The request is named after its chat.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _centre: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let chat = response.notification().request().identifier().to_string();
            let app = APP.get();
            if let Some(app) = app {
                super::show(app);
            }
            let engine = app.and_then(tauri::Manager::try_state::<Arc<Engine>>);
            match engine.map(|engine| Arc::clone(&engine)) {
                // A click that started Lemnos may wait for Chat: not on the main thread.
                Some(engine) => {
                    std::thread::spawn(move || notices::clicked(APP.get(), &engine, chat));
                }
                None => notices::tapped(app, chat),
            }
            done.call(());
        }
    }
);

/// Hears clicks from now on. Said before the app has launched.
pub fn hear_clicks() {
    let Some(centre) = centre() else {
        return;
    };
    // SAFETY: NSObject's `init`.
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
    centre.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The centre holds it weakly, and it is wanted as long as the program runs.
    std::mem::forget(delegate);
}

/// The app is there: a click now brings its window.
pub fn answer_clicks(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Where the person's permission stands.
pub fn permission() -> Permission {
    let Some(centre) = centre() else {
        return Permission::Unavailable;
    };
    let (tell, told) = mpsc::channel();
    let answer = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: the centre hands over a valid object for the length of the call.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let _ = tell.send(status);
    });
    centre.getNotificationSettingsWithCompletionHandler(&answer);
    match told.recv_timeout(Duration::from_secs(5)) {
        Ok(UNAuthorizationStatus::NotDetermined) => Permission::Prompt,
        Ok(UNAuthorizationStatus::Denied) => Permission::Denied,
        Ok(_) => Permission::Granted,
        Err(_) => Permission::Unavailable,
    }
}

/// Asks the person for permission, and tells the interface once they have answered.
pub fn ask(app: &AppHandle) {
    let Some(centre) = centre() else {
        return;
    };
    let app = app.clone();
    let answer = RcBlock::new(move |_granted: Bool, _error: *mut NSError| {
        if let Err(e) = app.emit("notices-changed", ()) {
            eprintln!("could not tell the interface about notices: {e}");
        }
    });
    centre.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &answer,
    );
}

/// Shows one notice; the system drops it unless the person has allowed notices. A chat's newer
/// notice takes the place of its older one.
pub fn post(notice: &Notice, sound: bool) {
    let Some(centre) = centre() else {
        return;
    };
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notice.title));
    content.setBody(&NSString::from_str(notice.words.text()));
    if sound && notice.words == Words::Done {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&notice.chat),
        &content,
        None,
    );
    centre.addNotificationRequest_withCompletionHandler(&request, None);
}
