# Authentication settings

Open **Admin → Access Control → Authentication** as a system Admin.

- **Allow self-registration** controls both the public registration form and its submission. New self-registered accounts still need approval. Admins can create an approved Member even when public registration is off.
- **Two-factor authentication** can be optional, required for administrators (including accounts with delegated administrative permissions), or required for all approved users. Affected users without an authenticator are sent to setup before they can access the workspace. Already-enrolled users without a verified browser session must sign in again. Required users cannot disable their authenticator. This policy applies to browser sign-in and workspace access, not to Git SSH keys, personal access tokens, or project API keys.
- **Sign-in methods** lets admins configure and enable Google without disabling password sign-in or changing anyone's local role or approval.

## Enable Google

1. In Google Cloud, use an OAuth client of type **Web application**. In **Authorized redirect URIs**, add the exact URI displayed on the Authentication page. It uses the configured application URL and the path `/login/google/callback`. For testing, use a Google-supported localhost callback rather than a `.test` hostname. See [Google's redirect URI rules](https://developers.google.com/identity/protocols/oauth2/web-server#uri-validation).
2. Enter the OAuth **Client ID** and **Client secret** in DevOption, enable Google, and save. The secret is encrypted in the database and is never sent back to the page. Leave the field blank to retain it. Enter the matching secret when changing the client ID.
3. While signed in to DevOption, open **Profile Settings → Connected sign-in methods → Connect Google**. Use the Google account with the same verified email. After linking, **Continue with Google** signs in to that same DevOption account using Google's stable account ID. DevOption still applies its approval and two-factor checks.

Google is a sign-in method for existing, explicitly linked DevOption accounts. It does not create accounts or link them automatically by email. Disabling Google leaves links and password sign-in intact. Users can disconnect their linked Google account from Profile Settings.
