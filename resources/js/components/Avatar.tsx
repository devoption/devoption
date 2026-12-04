import type { AuthUser } from '../types';

interface AvatarProps {
    user: Pick<AuthUser, 'name' | 'initials' | 'avatar_url'>;
    src?: string | null;
    size?: 'sm' | 'md' | 'lg';
}

const SIZE_CLASSES: Record<NonNullable<AvatarProps['size']>, string> = {
    sm: 'size-8 text-xs',
    md: 'size-10 text-sm',
    lg: 'size-18 text-xl',
};

export function Avatar({ user, src, size = 'sm' }: AvatarProps) {
    const imageUrl = src === undefined ? user.avatar_url : src;
    const dimensions = SIZE_CLASSES[size];

    if (imageUrl) {
        return <img src={imageUrl} alt={user.name} className={`${dimensions} shrink-0 rounded-full object-cover`} />;
    }

    return (
        <span
            aria-hidden="true"
            className={`${dimensions} inline-flex shrink-0 items-center justify-center rounded-full bg-brand-subtle font-medium text-brand select-none`}
        >
            {user.initials}
        </span>
    );
}
