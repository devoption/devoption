# Support impersonation

In **Admin → Users**, choose **View as user** on an eligible account. Only approved accounts with the system Admin role can start an impersonation. The target must be a different, approved account with a workspace role and no admin permissions.

The workspace runs under the target's identity in read-only mode. Admin pages, personal settings, and changes to workspace data are unavailable during the session. Choose **Back to Admin Users** in the banner to restore your own account and return to the Users list with your original search and status filters. Signing out closes the support session without signing out the target on their other devices.

Support sessions expire after 30 minutes, or sooner if the administrator loses access or changes their password, or if the target loses workspace access or gains admin permissions. An invalidated session requires a fresh login. Impersonation requires server-side session storage so the replaced session ID can be invalidated.

The `support_impersonations` audit table records the initiating administrator, target, start, expiry, and any observed end reason. It does not record passwords, tokens, or the target's activity.
