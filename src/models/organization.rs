use std::collections::HashSet;

use laravel::auth::{Access, policy};
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, join_row, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Repository, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationRole {
    Owner,
    Admin,
    #[default]
    Member,
}

impl OrganizationRole {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Admin => "Admin",
            Self::Member => "Member",
        }
    }

    pub const fn rank(self) -> u8 {
        match self {
            Self::Member => 1,
            Self::Admin => 2,
            Self::Owner => 3,
        }
    }

    pub const fn can_manage(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub const fn is_owner(self) -> bool {
        matches!(self, Self::Owner)
    }
}

#[join_row(table = "organization_user")]
pub struct OrganizationMembership {
    #[default]
    pub role: OrganizationRole,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Organization {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub full_path: String,
    pub description: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub members: BelongsToMany<User, OrganizationMembership>,
}

impl Organization {
    pub const MAX_DEPTH: usize = 8;

    /// Top-level route segments reserved by DevOption system paths.
    pub const RESERVED_ROOT_SLUGS: &'static [&'static str] = &[
        "-",
        "admin",
        "api",
        "assets",
        "build",
        "create",
        "dashboard",
        "forgot-password",
        "ideas",
        "login",
        "logout",
        "new",
        "organizations",
        "pending-approval",
        "register",
        "reset-password",
        "settings",
        "storage",
        "two-factor-challenge",
        "up",
        "users",
    ];

    /// Segments reserved at any depth (e.g., `/-/` action sentinel).
    pub const RESERVED_SEGMENT_SLUGS: &'static [&'static str] = &["-", ".", ".."];

    /// Normalize a namespace segment (allows `a-z`, `0-9`, `-`, `_`, and interior `.`).
    pub fn normalize_slug(value: &str) -> String {
        let ascii = value.trim().ascii().to_lowercase();
        let mut out = String::with_capacity(ascii.len());
        let mut prev_sep = true;

        for ch in ascii.chars() {
            if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
                out.push(ch);
                prev_sep = false;
            } else if matches!(ch, '-' | '_' | '.') {
                if !prev_sep {
                    out.push(ch);
                    prev_sep = true;
                }
            } else if !prev_sep {
                out.push('-');
                prev_sep = true;
            }
        }

        out.trim_matches(|ch: char| matches!(ch, '-' | '_' | '.')).to_owned()
    }

    pub fn is_valid_slug(slug: &str) -> bool {
        !slug.is_empty()
            && !slug.contains("..")
            && !slug.ends_with(".git")
            && !Self::RESERVED_SEGMENT_SLUGS.contains(&slug)
    }

    pub fn is_reserved_slug(slug: &str, is_root: bool) -> bool {
        if Self::RESERVED_SEGMENT_SLUGS.contains(&slug) {
            return true;
        }

        is_root && Self::RESERVED_ROOT_SLUGS.contains(&slug)
    }

    pub fn build_full_path(parent: Option<&Self>, slug: &str) -> String {
        match parent {
            Some(parent) => format!("{}/{slug}", parent.full_path),
            None => slug.to_owned(),
        }
    }

    pub fn url(&self) -> String {
        format!("/{}", self.full_path)
    }

    pub fn settings_url(&self) -> String {
        format!("/{}/-/settings", self.full_path)
    }

    pub fn initials(&self) -> String {
        let mut initials = String::with_capacity(2);
        for word in self.name.split_whitespace().take(2) {
            if let Some(ch) = word.chars().next() {
                initials.extend(ch.to_uppercase());
            }
        }

        if initials.is_empty() {
            initials.push('O');
        }

        initials
    }

    pub async fn find_by_full_path(path: &str) -> laravel::Result<Option<Self>> {
        let normalized = path.trim_matches('/');
        if normalized.is_empty() {
            return Ok(None);
        }

        Self::first_where(Self::full_path.eq(normalized)).await
    }

    /// Returns ancestors ordered from root down to direct parent (excluding `self`).
    pub async fn ancestors(&self) -> laravel::Result<Vec<Self>> {
        let mut chain = Vec::new();
        let mut seen = HashSet::from([self.id]);
        let mut current_parent_id = self.parent_id;

        while let Some(parent_id) = current_parent_id {
            if !seen.insert(parent_id) || chain.len() >= Self::MAX_DEPTH {
                break;
            }

            let Some(parent) = Self::find(parent_id).await? else {
                break;
            };

            current_parent_id = parent.parent_id;
            chain.push(parent);
        }

        chain.reverse();
        Ok(chain)
    }

    pub async fn depth(&self) -> laravel::Result<usize> {
        Ok(self.ancestors().await?.len())
    }

    pub async fn children(&self) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::parent_id.eq(self.id))
            .order_by(Self::name)
            .get()
            .await
    }

    pub async fn descendants_count(&self) -> laravel::Result<u64> {
        let prefix = format!("{}/", self.full_path);

        Self::query().filter(Self::full_path.starts_with(&prefix)).count().await
    }

    pub async fn direct_role_for(&self, user: &User) -> laravel::Result<Option<OrganizationRole>> {
        let member = self.members().joined().find(user.id).await?;

        Ok(member.map(|joined| joined.join.role))
    }

    /// Returns `(highest_role, inherited)` considering `self` and all ancestor organizations.
    /// `inherited` is `true` when the user has no direct membership on `self` (or their highest role comes solely from an ancestor).
    pub async fn effective_role_for(&self, user: &User) -> laravel::Result<Option<(OrganizationRole, bool)>> {
        let direct = self.direct_role_for(user).await?;
        let ancestors = self.ancestors().await?;

        let mut best_inherited: Option<OrganizationRole> = None;
        for ancestor in &ancestors {
            if let Some(role) = ancestor.direct_role_for(user).await?
                && best_inherited.is_none_or(|current| role.rank() > current.rank())
            {
                best_inherited = Some(role);
            }
        }

        match (direct, best_inherited) {
            (Some(direct_role), Some(inherited_role)) => {
                if inherited_role.rank() > direct_role.rank() {
                    Ok(Some((inherited_role, true)))
                } else {
                    Ok(Some((direct_role, false)))
                }
            }
            (Some(direct_role), None) => Ok(Some((direct_role, false))),
            (None, Some(inherited_role)) => Ok(Some((inherited_role, true))),
            (None, None) => Ok(None),
        }
    }

    pub async fn role_for(&self, user: &User) -> laravel::Result<Option<OrganizationRole>> {
        Ok(self.effective_role_for(user).await?.map(|(role, _)| role))
    }

    pub async fn owners_count(&self) -> laravel::Result<u64> {
        self.members()
            .query()
            .filter(OrganizationMembership::role.eq(OrganizationRole::Owner))
            .count()
            .await
    }

    /// Rewrites `full_path` for every descendant organization and repository after this organization's `full_path` changes.
    pub async fn rewrite_descendant_paths(old_full_path: &str, new_full_path: &str) -> laravel::Result<()> {
        let old_prefix = format!("{old_full_path}/");
        let new_prefix = format!("{new_full_path}/");

        let descendants = Self::query()
            .filter(Self::full_path.starts_with(&old_prefix))
            .get()
            .await?;

        for mut descendant in descendants {
            if let Some(suffix) = descendant.full_path.strip_prefix(&old_prefix) {
                let updated_path = format!("{new_prefix}{suffix}");
                update!(descendant {
                    full_path: updated_path,
                })
                .await?;
            }
        }

        let repositories = Repository::query()
            .filter(Repository::full_path.starts_with(&old_prefix))
            .get()
            .await?;

        for mut repository in repositories {
            if let Some(suffix) = repository.full_path.strip_prefix(&old_prefix) {
                let updated_path = format!("{new_prefix}{suffix}");
                update!(repository {
                    full_path: updated_path,
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Returns whether any organization or repository already occupies `full_path`.
    pub async fn namespace_taken(
        full_path: &str,
        ignore_org_id: Option<u64>,
        ignore_repo_id: Option<u64>,
    ) -> laravel::Result<bool> {
        let mut org_query = Self::query().filter(Self::full_path.eq(full_path));
        if let Some(id) = ignore_org_id {
            org_query = org_query.filter(Self::id.ne(id));
        }
        if org_query.exists().await? {
            return Ok(true);
        }

        let mut repo_query = Repository::query().filter(Repository::full_path.eq(full_path));
        if let Some(id) = ignore_repo_id {
            repo_query = repo_query.filter(Repository::id.ne(id));
        }

        repo_query.exists().await
    }
}

pub struct OrganizationPolicy;

#[policy]
impl OrganizationPolicy {
    pub async fn create_root(user: &User) -> laravel::Result<Access> {
        if user.is_admin().await? {
            Ok(Access::allow())
        } else {
            Ok(Access::deny(
                "Only platform administrators can create top-level organizations.",
            ))
        }
    }

    pub async fn create_child(user: &User, parent: &Organization) -> laravel::Result<Access> {
        Self::update(user, parent).await
    }

    pub async fn view(user: &User, organization: &Organization) -> laravel::Result<Access> {
        if user.is_admin().await? || organization.effective_role_for(user).await?.is_some() {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }

    pub async fn update(user: &User, organization: &Organization) -> laravel::Result<Access> {
        if user.is_admin().await? {
            return Ok(Access::allow());
        }

        match organization.effective_role_for(user).await? {
            Some((role, _)) if role.can_manage() => Ok(Access::allow()),
            Some(_) => Ok(Access::deny("Only organization owners or admins can update settings.")),
            None => Ok(Access::deny_as_not_found()),
        }
    }

    pub async fn manage_members(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Self::update(user, organization).await
    }

    pub async fn delete(user: &User, organization: &Organization) -> laravel::Result<Access> {
        if user.is_admin().await? {
            return Ok(Access::allow());
        }

        match organization.effective_role_for(user).await? {
            Some((role, _)) if role.is_owner() => Ok(Access::allow()),
            Some(_) => Ok(Access::deny("Only organization owners can delete an organization.")),
            None => Ok(Access::deny_as_not_found()),
        }
    }
}

#[factory(Organization)]
pub struct OrganizationFactory;

impl OrganizationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organization> {
        let slug = fake.unique().slug();
        let name = slug.replace('-', " ").title();

        create!(Organization {
            name,
            slug: slug.clone(),
            full_path: slug,
            description: Some(fake.sentence()),
        })
    }
}
