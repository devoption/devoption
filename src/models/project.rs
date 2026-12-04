use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Organization, OrganizationPolicy, Repository, User};

#[model]
pub struct Project {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[has_many]
    pub repositories: HasMany<Repository>,
}

impl Project {
    pub const RESERVED_SLUGS: &'static [&'static str] = &["new", "create", "settings", "edit", "-"];

    pub fn normalize_slug(value: &str) -> String {
        Organization::normalize_slug(value)
    }

    pub fn is_valid_slug(slug: &str) -> bool {
        Organization::is_valid_slug(slug) && !Self::RESERVED_SLUGS.contains(&slug)
    }

    pub fn url(&self, organization: &Organization) -> String {
        format!("/{}/-/projects/{}", organization.full_path, self.slug)
    }

    pub fn settings_url(&self, organization: &Organization) -> String {
        format!("/{}/-/projects/{}/settings", organization.full_path, self.slug)
    }

    pub async fn find_in_organization(organization: &Organization, slug: &str) -> laravel::Result<Option<Self>> {
        Self::first_where(Self::organization_id.eq(organization.id) & Self::slug.eq(slug)).await
    }
}

pub struct ProjectPolicy;

#[policy]
impl ProjectPolicy {
    pub async fn create(user: &User, organization: &Organization) -> laravel::Result<Access> {
        OrganizationPolicy::update(user, organization).await
    }

    pub async fn view(user: &User, project: &Project) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(project.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::view(user, &organization).await
    }

    pub async fn update(user: &User, project: &Project) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(project.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::update(user, &organization).await
    }

    pub async fn delete(user: &User, project: &Project) -> laravel::Result<Access> {
        let Some(organization) = Organization::find(project.organization_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        OrganizationPolicy::delete(user, &organization).await
    }
}

#[factory(Project)]
pub struct ProjectFactory;

impl ProjectFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Project> {
        let slug = fake.unique().slug();
        let name = slug.replace('-', " ");

        create!(Project {
            organization: Organization::factory(),
            name,
            slug,
            description: Some(fake.sentence()),
        })
    }
}
