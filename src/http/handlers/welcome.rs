use laravel::inertia::{self, Page, props};

use crate::models::AuthenticationSetting;

pub async fn show() -> laravel::Result<Page> {
    let settings = AuthenticationSetting::current().await?;
    Ok(inertia::render(
        "Welcome",
        props! { laravelVersion => laravel::VERSION, registrationEnabled => settings.registration_enabled },
    ))
}
