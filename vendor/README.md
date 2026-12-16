# Reviewed dependency changes

Two path overrides are tracked so a fresh checkout builds with the same patches. Retain upstream license files. No global Cargo registry files are edited.

* dtls 0.17.4 from crates.io, MIT or Apache-2.0. Updated the x25519-dalek dependency to 3 with static_secrets and getrandom, and replaced the old RNG call in src/curve/named_curve.rs with StaticSecret::random(). The lockfile resolves curve25519-dalek 5.1.0. Remove the override when upstream adopts the new API.
* gpui_renderer_d3d11 0.3.0 from crates.io, Apache-2.0. The Rust renderer splits the solid quad batch at the reserved window backdrop defined by src/ui.rs. The fragment shader samples a temporary copy of the current GPU render target at nine bilinear offsets. Slot t4 is cleared immediately after the draw. Only the modal uses this copy. Preserve the marker in both files when rebasing. The tint fallback applies if the GPU copy cannot be created.

The D3D11 renderer also signals the notification HWND after a successful presentation. The application registers only the current toast window and cancels pending signals before teardown. Recheck hidden-window rendering and rapid dismissal when updating this crate.

Review changes against each published crate before bumping it. Re-run cargo audit, the media loopback tests, and visual checks of feedback, source selection and welcome overlays on Windows.
