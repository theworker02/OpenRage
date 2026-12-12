# Security policy

## Supported versions

Security fixes are applied to the latest tagged OpenRage release and `main`.

## Reporting a vulnerability

Do not post sensitive vulnerability details in a public issue. Use GitHub private
vulnerability reporting for this repository when it is enabled, or contact the
repository owner through the private contact route listed on the GitHub profile.

Include a minimal reproduction, affected version/commit, impact, and any proposed
mitigation. Do not include proprietary game assets, credentials, keys, or access
control bypasses in a report.

## API deployment notes

`openrage-api` is read-only and binds to `127.0.0.1` by default. Operators who
expose it publicly are responsible for TLS, rate limits, request-size limits,
monitoring, dependency updates, and reverse-proxy hardening. The service is not an
authentication provider and must not be treated as one.
