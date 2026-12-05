use laravel::auth::{Access, Authenticatable, RememberToken, policy};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Organization, OrganizationMembership, Permission, Role};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub avatar_path: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    pub approved_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<Encrypted<Vec<String>>>,
    pub two_factor_confirmed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub roles: BelongsToMany<Role>,
    #[belongs_to_many]
    pub organizations: BelongsToMany<Organization, OrganizationMembership>,
}

impl User {
    pub fn is_approved(&self) -> bool {
        self.approved_at.is_some()
    }

    pub async fn has_access(&self) -> laravel::Result<bool> {
        if !self.is_approved() {
            return Ok(false);
        }

        self.roles().query().exists().await
    }

    pub async fn has_role(&self, slug: &str) -> laravel::Result<bool> {
        self.roles().query().filter(Role::slug.eq(slug)).exists().await
    }

    pub async fn is_admin(&self) -> laravel::Result<bool> {
        if !self.is_approved() {
            return Ok(false);
        }

        self.has_role(Role::ADMIN).await
    }

    pub async fn can_be_impersonated(&self) -> laravel::Result<bool> {
        if !self.is_approved() {
            return Ok(false);
        }
        let roles = self.roles().get().await?;
        Ok(!roles.is_empty() && !roles.iter().any(Role::has_admin_permissions))
    }

    pub async fn has_permission(&self, permission: Permission) -> laravel::Result<bool> {
        if !self.is_approved() {
            return Ok(false);
        }

        let roles = self.roles().get().await?;

        Ok(roles.iter().any(|role| role.has_permission(permission)))
    }

    pub fn has_two_factor_enabled(&self) -> bool {
        self.two_factor_secret.is_some() && self.two_factor_confirmed_at.is_some()
    }

    pub fn has_pending_two_factor(&self) -> bool {
        self.two_factor_secret.is_some() && self.two_factor_confirmed_at.is_none()
    }

    pub fn name(&self) -> String {
        match (self.first_name.trim(), self.last_name.trim()) {
            ("", last) => last.to_owned(),
            (first, "") => first.to_owned(),
            (first, last) => format!("{first} {last}"),
        }
    }

    pub fn initials(&self) -> String {
        let mut initials = String::with_capacity(2);

        if let Some(ch) = self.first_name.trim().chars().next() {
            initials.extend(ch.to_uppercase());
        }

        if let Some(ch) = self.last_name.trim().chars().next() {
            initials.extend(ch.to_uppercase());
        }

        if initials.is_empty()
            && let Some(ch) = self.email.trim().chars().next()
        {
            initials.extend(ch.to_uppercase());
        }

        initials
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(user.name())
    }
}

pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    pub async fn view_dashboard(user: &User) -> laravel::Result<bool> {
        user.has_permission(Permission::AccessAdmin).await
    }

    pub async fn impersonate(user: &User) -> laravel::Result<bool> {
        user.is_admin().await
    }
}

pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        user.has_permission(Permission::ManageUsers).await
    }

    pub async fn create(user: &User) -> laravel::Result<bool> {
        user.has_permission(Permission::ManageUsers).await
    }

    pub async fn update(user: &User, _target: &User) -> laravel::Result<bool> {
        user.has_permission(Permission::ManageUsers).await
    }

    pub async fn delete(user: &User, target: &User) -> laravel::Result<Access> {
        if !user.has_permission(Permission::ManageUsers).await? {
            return Ok(Access::deny("You are not authorized to delete users."));
        }

        if user.id == target.id {
            return Ok(Access::deny(
                "You cannot delete your own account from the admin dashboard.",
            ));
        }

        Ok(Access::allow())
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            first_name: fake.first_name(),
            last_name: fake.last_name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn pending(self) -> Self {
        self.state(|user, _| user.approved_at(None::<Timestamp>))
    }

    pub fn member(self) -> Self {
        self.state(|user, _| user.approved_at(laravel::now()))
            .after_creating(|user| async move {
                let role = Role::find_or_create_system(Role::MEMBER).await?;
                user.roles().attach(&role).await?;
                Ok(())
            })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.approved_at(laravel::now()))
            .after_creating(|user| async move {
                let role = Role::find_or_create_system(Role::ADMIN).await?;
                user.roles().attach(&role).await?;
                Ok(())
            })
    }
}
