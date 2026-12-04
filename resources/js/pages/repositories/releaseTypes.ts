import type { BreadcrumbItem } from '../../layouts/AppLayout';

export interface ReleaseRepository {
    name: string;
    fullPath: string;
    defaultBranch: string;
    canManage: boolean;
    projectName: string;
    projectUrl: string;
    ancestors: { name: string; fullPath: string }[];
}

export interface GitTag {
    name: string;
    objectSha: string;
    commitSha: string | null;
    annotated: boolean;
}

export interface ReleaseSummary {
    id: number;
    tagName: string;
    commitSha: string;
    title: string;
    createdAt: string;
}

export function releaseBreadcrumbs(repository: ReleaseRepository, ...items: BreadcrumbItem[]): BreadcrumbItem[] {
    return [
        { label: 'Dashboard', href: '/dashboard' },
        ...repository.ancestors.map((ancestor) => ({ label: ancestor.name, href: `/${ancestor.fullPath}` })),
        { label: repository.projectName, href: repository.projectUrl },
        { label: repository.name, href: `/${repository.fullPath}` },
        ...items,
    ];
}
