## Summary

Describe what this PR changes and why.

## Type of Change

- [ ] Bug fix
- [ ] Feature / enhancement
- [ ] Documentation / landing page
- [ ] CI / tooling / maintenance

## Checklist

- [ ] `cd frontend && npm run build` passes (if frontend changed)
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] Compression rule changes include unit tests guaranteeing `compressed_bytes <= original_bytes` and preserving critical errors/paths
- [ ] `crates/tokencut-core` stays free of GUI dependencies

## Related Issues

Closes #
