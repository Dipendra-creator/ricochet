//! App-wide keyboard actions.

use gpui::{actions, App, KeyBinding};

actions!(
    ricochet,
    [
        Send,
        Save,
        NewRequest,
        CloseTab,
        ImportCurl,
        SyncNow,
        OpenFolder,
        FocusUrl,
        DismissOverlay,
        Quit
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("secondary-enter", Send, None),
        KeyBinding::new("secondary-s", Save, None),
        KeyBinding::new("secondary-n", NewRequest, None),
        KeyBinding::new("secondary-w", CloseTab, None),
        KeyBinding::new("secondary-i", ImportCurl, None),
        KeyBinding::new("secondary-shift-s", SyncNow, None),
        KeyBinding::new("secondary-o", OpenFolder, None),
        KeyBinding::new("secondary-l", FocusUrl, None),
        KeyBinding::new("escape", DismissOverlay, Some("Ricochet")),
        KeyBinding::new("secondary-q", Quit, None),
    ]);
}
