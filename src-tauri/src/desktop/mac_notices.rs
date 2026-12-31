//! The macOS notification centre: asking, posting and hearing a click.
// The centre's delegate is an Objective-C class of our own, which Rust counts as unsafe.
#![allow(unsafe_code)]

use std::sync::mpsc;
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use lemnos_notices::{Notice, Words};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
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

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this one has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "LemnosNoticeDelegate"]
    #[ivars = AppHandle]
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
            super::show(self.ivars());
            notices::tapped(Some(self.ivars()), chat);
            done.call(());
        }
    }
);

/// Hears clicks from now on.
pub fn start(app: &AppHandle) {
    let Some(centre) = centre() else {
        return;
    };
    let this = Delegate::alloc().set_ivars(app.clone());
    // SAFETY: NSObject's `init`.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(this), init] };
    centre.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The centre holds it weakly, and it is wanted as long as the program runs.
    std::mem::forget(delegate);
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

/// Asks, if the system has not yet, and then does `then` if it is allowed.
fn allowed(centre: &UNUserNotificationCenter, then: impl Fn() + 'static) {
    let answer = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        if granted.as_bool() {
            then();
        }
    });
    centre.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &answer,
    );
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

/// Shows one notice, asking for permission first if this is the first. A chat's newer notice
/// takes the place of its older one.
pub fn post(notice: &Notice, sound: bool) {
    let Some(centre) = centre() else {
        return;
    };
    let chat = notice.chat.clone();
    let title = notice.title.clone();
    let words = notice.words.text();
    let sound = sound && notice.words == Words::Done;
    allowed(&centre, move || {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(words));
        if sound {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        }
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&chat),
            &content,
            None,
        );
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&request, None);
    });
}
