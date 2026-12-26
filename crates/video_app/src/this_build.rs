//! What this program was told when it was built.

/// The channel and commit this program was built from. `None` when it was not built to be handed out. Read here and not
/// in the crate for updates: every change is another commit, and only this crate is then built again for it.
pub fn own_build() -> Option<(app_update::Channel, &'static str)> {
    Some((app_update::Channel::from_code(option_env!("APP_CHANNEL")?)?, option_env!("APP_COMMIT")?))
}

/// The name of a quick build: one that a thread puts on his PC before the tests have run (`cargo xtask quick <name>`).
/// It lies beside the app, works on a copy of his project, and never updates itself.
pub fn quick_build() -> Option<&'static str> {
    option_env!("APP_QUICK")
}

/// The name of the app. A quick build says which one it is, as several can lie side by side.
pub fn name_of_this_build() -> String {
    let name = app_labels::text("app.name");
    quick_build().map_or_else(|| name.to_owned(), |quick| format!("{name} {quick}"))
}
