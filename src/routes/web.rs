use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::head::Head;
use laravel::prelude::*;

use crate::http::handlers::{
    admin, avatars, dashboard, namespaces, organizations, password_resets, passwords, pending_approvals,
    personal_access_tokens, profiles, registrations, sessions, ssh_keys, two_factor, two_factor_challenges,
    two_factor_confirmations, two_factor_recovery_codes, welcome,
};
use crate::http::middleware::{ensure_admin, ensure_approved};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route
            .get("/login", sessions::create)
            .with_head(Head::new().title("Log in"));
        route.post("/login", sessions::store);
        route
            .get("/two-factor-challenge", two_factor_challenges::create)
            .with_head(Head::new().title("Two-factor authentication"));
        route.post("/two-factor-challenge", two_factor_challenges::store);
        route
            .get("/register", registrations::create)
            .with_head(Head::new().title("Register"));
        route.post("/register", registrations::store);
        route
            .get("/forgot-password", password_resets::create)
            .with_head(Head::new().title("Forgot password"));
        route.post("/forgot-password", password_resets::store);
        route
            .get("/reset-password/{token}", password_resets::edit)
            .with_head(Head::new().title("Reset password"));
        route.post("/reset-password", password_resets::update);
    });

    route.middleware(Authenticate).group(|route| {
        route
            .get("/pending-approval", pending_approvals::show)
            .with_head(Head::new().title("Pending Approval"));
        route.post("/logout", sessions::destroy);
    });

    route.middleware((Authenticate, ensure_approved)).group(|route| {
        route
            .get("/dashboard", dashboard::show)
            .with_head(Head::new().title("Dashboard"));
        route
            .get("/organizations/new", organizations::create_root)
            .middleware(ensure_admin)
            .with_head(Head::new().title("New Organization"));
        route
            .post("/organizations", organizations::store_root)
            .middleware(ensure_admin);
        route
            .get("/settings/profile", profiles::edit)
            .with_head(Head::new().title("Profile Settings"));
        route.patch("/settings/profile", profiles::update);
        route.delete("/settings/profile", profiles::destroy);
        route.post("/settings/avatar", avatars::store);
        route.delete("/settings/avatar", avatars::destroy);
        route.put("/settings/password", passwords::update);
        route.post("/settings/two-factor", two_factor::store);
        route.delete("/settings/two-factor", two_factor::destroy);
        route.post("/settings/two-factor/confirm", two_factor_confirmations::store);
        route.delete("/settings/two-factor/confirm", two_factor_confirmations::destroy);
        route.post("/settings/two-factor/recovery-codes", two_factor_recovery_codes::store);
        route.post("/settings/ssh-keys", ssh_keys::store);
        route.delete("/settings/ssh-keys/{ssh_key}", ssh_keys::destroy);
        route.post("/settings/tokens", personal_access_tokens::store);
        route.delete(
            "/settings/tokens/{personal_access_token}",
            personal_access_tokens::destroy,
        );
    });

    route
        .prefix("/admin")
        .middleware((Authenticate, ensure_approved, ensure_admin))
        .group(|route| {
            route
                .get("/", admin::dashboard::show)
                .with_head(Head::new().title("Admin Overview"));
            route
                .get("/users", admin::users::index)
                .with_head(Head::new().title("Admin · Users"));
            route.patch("/users/{user}", admin::users::update);
            route.delete("/users/{user}", admin::users::destroy);
            route
                .get("/roles", admin::roles::index)
                .with_head(Head::new().title("Admin · Roles & Permissions"));
            route
                .get("/organizations", admin::organizations::index)
                .with_head(Head::new().title("Admin · Organizations"));
            route.get("/pipelines", admin::pipelines::index);
            route.patch("/pipelines/{kind}", admin::pipelines::update_template);
        });

    // GitLab-style clean namespace fallback (`/{full_path}`, `/{full_path}/-/settings`, `/{full_path}/-/new`, etc.).
    // Registered via `fallback` so `/storage/*` uploads and `public/*` static assets are always served first.
    route.fallback(namespaces::handle);
}
