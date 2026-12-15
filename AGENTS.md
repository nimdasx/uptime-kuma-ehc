# AGENTS.md

Project overview, structure, configuration and how to run it: see [README.md](README.md).

## Rules

1. Never add a `Co-Authored-By` line (or any "generated with" footer) to commit messages.
2. Never hardcode. No URLs, hosts, IPs, ports, paths, credentials, tokens, e-mails or personal data in source, config, docs or screenshots. Use environment variables, document them in `.env.example` and the README, and default to generic placeholders.
3. Always update `CHANGELOG.md` (written in Indonesian) before committing, and bump the version in `Cargo.toml` for versioned entries.
