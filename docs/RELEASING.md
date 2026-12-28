# Releasing OpenRage

OpenRage releases are source and tooling releases, not compatibility certifications. Every release must preserve the clean-room boundary and say what remains unknown.

## Maintainer checklist

1. Ensure the working tree is clean and review `git diff`.
2. Update the workspace version, release notes, and versioned container examples.
3. Run the focused gates:

   ```bash
   python tests/half_vertices.py
   cargo test -p openrage-runtime
   cargo test -p openrage-api
   cargo run -p openrage-research -- validate
   cargo run -p openrage-research -- evidence-check
   ```

4. Run `cargo test --workspace` before tagging when platform time permits.
5. Confirm no proprietary data, secrets, or generated local indexes are staged.
6. Commit release preparation, push `main`, then create and push an annotated tag such as `v0.4.0`.
7. Create the GitHub release from that tag. The release workflow publishes the API image to GitHub Container Registry.
8. Confirm the release and image are visible. Set GHCR package visibility to public in GitHub package settings if it is not inherited as public.

## Release notes standard

Every release should include notable original systems, API/CLI changes, verification commands actually run, explicit limitations, and attribution or licensing changes. Never describe a release as a commercial-engine replacement, retail-format validator, or redistribution of game content.
