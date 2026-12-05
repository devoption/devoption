export type StatusFilter = 'all' | 'pending' | 'approved';

export interface AdminStats {
    totalUsers: number;
    pendingUsers: number;
    approvedUsers: number;
    adminUsers: number;
    totalRoles: number;
    totalOrganizations: number;
}

export interface RoleChip {
    id: number;
    slug: string;
    name: string;
}

export interface AdminUserRow {
    id: number;
    firstName: string;
    lastName: string;
    name: string;
    initials: string;
    email: string;
    avatarUrl: string | null;
    approved: boolean;
    approvedAt: string | null;
    twoFactorEnabled: boolean;
    isSelf: boolean;
    canBeImpersonated: boolean;
    roles: RoleChip[];
    createdAt: string;
}

export interface PermissionLabel {
    key: string;
    label: string;
}

export interface RoleSummary {
    id: number;
    slug: string;
    name: string;
    description: string | null;
    isSystem: boolean;
    permissions: PermissionLabel[];
    usersCount: number;
}

export function formatAdminDate(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) {
        return iso;
    }

    return new Intl.DateTimeFormat(undefined, {
        month: 'short',
        day: 'numeric',
        year: 'numeric',
    }).format(date);
}

export function formatObservationTime(iso: string): string {
    const date = new Date(iso);
    return Number.isNaN(date.getTime())
        ? iso
        : date.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'medium' });
}
