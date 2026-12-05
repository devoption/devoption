use crate::models::{
    ClusterNode, DeploymentWorker, NodeArchitecture, PipelineArtifact, PipelinePromotion, PipelineRun, Project,
    Repository, RepositoryKind, RepositoryRelease,
};

use super::pipelines::{registry, root};

pub const EVIDENCE_ROLES: [&str; 2] = ["manifest", "signature"];

pub struct SignedBundle {
    pub run_id: u64,
    packages: Vec<(NodeArchitecture, PipelineArtifact)>,
}

impl SignedBundle {
    pub fn package_for(&self, architecture: NodeArchitecture) -> Option<&PipelineArtifact> {
        self.packages
            .iter()
            .find_map(|(arch, package)| (*arch == architecture).then_some(package))
    }
}

pub async fn bundle(repository: &Repository, release: &RepositoryRelease) -> laravel::Result<Option<SignedBundle>> {
    if repository.kind != RepositoryKind::LaravelRustApp {
        return Ok(None);
    }
    let Some(promotion) = PipelinePromotion::first_where(
        PipelinePromotion::repository_id.eq(repository.id)
            & PipelinePromotion::release_id.eq(release.id)
            & PipelinePromotion::commit_sha.eq(&release.commit_sha),
    )
    .await?
    else {
        return Ok(None);
    };
    let Some(run) = PipelineRun::first_where(
        PipelineRun::repository_id.eq(repository.id)
            & PipelineRun::id.eq(promotion.run_id)
            & PipelineRun::kind.eq(repository.kind.key())
            & PipelineRun::status.eq("passed"),
    )
    .await?
    else {
        return Ok(None);
    };
    let roles = [
        "package",
        "package-linux-arm64",
        "package-linux-amd64",
        "manifest",
        "signature",
    ];
    let outputs = PipelineArtifact::query()
        .filter(PipelineArtifact::run_id.eq(run.id) & PipelineArtifact::role.is_in(roles))
        .get()
        .await?;
    if !EVIDENCE_ROLES
        .iter()
        .all(|role| outputs.iter().any(|item| item.role == *role))
    {
        return Ok(None);
    }
    let mut packages = Vec::new();
    let modern = outputs
        .iter()
        .any(|item| registry::package_architecture(&item.role).is_some());
    if modern {
        for item in outputs {
            if let Some(arch) = registry::package_architecture(&item.role) {
                packages.push((arch, item));
            }
        }
        if packages.len() != registry::APP_PACKAGES.len() {
            return Ok(None);
        }
    } else if let Some(package) = outputs.into_iter().find(|item| item.role == "package")
        && let Some(arch) = registry::bundle_architecture(registry::blob_path(&root(), &package.digest)?).await?
    {
        packages.push((arch, package));
    }
    Ok((!packages.is_empty()).then_some(SignedBundle {
        run_id: run.id,
        packages,
    }))
}

pub async fn eligible_node(cluster_id: u64) -> laravel::Result<Option<ClusterNode>> {
    let mut nodes = ClusterNode::query()
        .filter(ClusterNode::cluster_id.eq(cluster_id) & ClusterNode::revoked_at.is_null())
        .limit(2)
        .get()
        .await?;
    if nodes.len() != 1 {
        return Ok(None);
    }
    Ok(nodes
        .pop()
        .filter(|node| node.status(laravel::now().timestamp()) == "connected"))
}

pub async fn worker_ready(node_id: u64) -> laravel::Result<bool> {
    Ok(DeploymentWorker::first_where(DeploymentWorker::node_id.eq(node_id))
        .await?
        .is_some_and(|worker| laravel::now().timestamp().as_second() - worker.last_poll_at.as_second() < 180))
}

pub async fn granted(repository_id: u64, cluster_id: u64) -> laravel::Result<bool> {
    let Some(repository) = Repository::find(repository_id).await? else {
        return Ok(false);
    };
    let Some(project) = Project::find(repository.project_id).await? else {
        return Ok(false);
    };
    Ok(super::infrastructure::targets_for(&project)
        .await?
        .iter()
        .any(|cluster| cluster.id == cluster_id))
}
