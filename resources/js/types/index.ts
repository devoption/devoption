export interface AuthRole {
    id: number;
    slug: string;
    name: string;
}

export interface AuthUser {
    id: number;
    first_name: string;
    last_name: string;
    name: string;
    initials: string;
    email: string;
    avatar_url: string | null;
    two_factor_enabled: boolean;
    approved: boolean;
    has_access: boolean;
    is_admin: boolean;
    roles: AuthRole[];
    permissions: string[];
}

export interface SharedProps {
    name: string;
    status: string | null;
    auth: {
        user: AuthUser | null;
        impersonating: boolean;
    };
    admin: {
        pendingUsersCount: number | null;
    };
    [key: string]: unknown;
}
