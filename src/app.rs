use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::PreventRequestForgery;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, restrict_impersonation};
use crate::models::User;
use crate::routes;
use crate::support::system_mail::{MAILER, SmtpTransport};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| {
            config.mail.add_mailer(MAILER, MailerConfig::custom(MAILER));
        })
        .with_services(|app| {
            app.mail().extend(MAILER, async |_, _| Ok(SmtpTransport));
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            errors.dont_flash(["client_secret", "smtp_password"]);
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["127.0.0.1", "::1"]);
            middleware.replace(PreventRequestForgery::new().except(["*.git/*"]));
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(restrict_impersonation);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
