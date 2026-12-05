# System email

Open **Admin → Platform → System email** as a system Admin to configure an SMTP relay. Enter the provider's hostname, port, required encryption mode, username, and SMTP password or token. Set the From address and name to the sender your provider authorized for this application.

- Select **STARTTLS** for a relay that upgrades the connection, commonly on port 587, or **TLS (implicit)** for a relay that expects TLS immediately, commonly on port 465. The app verifies the relay's certificate and does not send credentials or messages over an unencrypted connection.
- You can save the connection details while the override is off and use **Check SMTP connection** before enabling it. This authenticates with the saved relay and sends no email. It does not verify that the From address is allowed or that a recipient's inbox receives a message.
- The saved SMTP password is encrypted and is never returned to the page. Leave the password blank to keep it when editing the sender or enabling or disabling the override. Enter it again when changing the hostname, port, encryption, or username.

New account setup and password reset messages use the saved SMTP provider when enabled. Otherwise they use the environment's configured mailer. An environment that uses the log mailer does not deliver email. These messages still require a running mail queue worker when using a background queue.

After upgrading workers to a version with SMTP support, configuration edits require no worker restart. Jobs already queued keep their selected mailer and sender. The SMTP transport reads current connection credentials when a job runs. If SMTP is disabled or the sender address changes before a queued SMTP message is sent, the job fails rather than forwarding it through an unintended sender or relay. Users can request a fresh password setup link through **Forgot password**.

For new system emails, use `system_mail::queue` so the message follows the same settings.
