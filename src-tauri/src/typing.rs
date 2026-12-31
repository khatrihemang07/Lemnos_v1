//! What a person types stays as typed. In a web view macOS would turn straight quotes into curly
//! ones and two hyphens into a dash, which breaks a command written in a message.

/// What `WebKit` reads from the app's own user defaults.
const OFF: [&str; 4] = [
    "WebAutomaticQuoteSubstitutionEnabled",
    "WebAutomaticDashSubstitutionEnabled",
    "WebAutomaticTextReplacementEnabled",
    "WebAutomaticSpellingCorrectionEnabled",
];

fn turn_off(mut set: impl FnMut(&str, bool)) {
    for key in OFF {
        set(key, false);
    }
}

/// Turns the system's text substitutions off for the whole app. The spelling checker's
/// underline is left as it is.
#[cfg(target_os = "macos")]
pub fn keep_as_typed() {
    use objc2_foundation::{NSString, NSUserDefaults};

    let defaults = NSUserDefaults::standardUserDefaults();
    turn_off(|key, on| defaults.setBool_forKey(on, &NSString::from_str(key)));
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_substitution_is_turned_off() {
        let mut set = Vec::new();
        super::turn_off(|key, on| set.push((key.to_owned(), on)));
        for kind in ["Quote", "Dash", "TextReplacement", "SpellingCorrection"] {
            assert!(
                set.iter().any(|(key, on)| key.contains(kind) && !on),
                "{kind}"
            );
        }
    }
}
