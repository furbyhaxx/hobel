# Live inspector client

- `inspect_actions.rs`: selectors, accessibility actions, keys and timed pointer sequences. `inspect_script.rs`: parse JSON steps before executing the flow. `capture.rs`: verify and save images and timing manifests. `base64.rs`: standard padded Base64 decoder.
- Use the existing connection in `../inspect.rs`. Keep JSON v1 aligned with `crates/hobel/src/inspector/protocol.rs` and cover the wire sequence in `../inspect_tests.rs`.
- Do not print tokens, injected text or pixel payloads in diagnostics. Return file paths and metadata for image results.
