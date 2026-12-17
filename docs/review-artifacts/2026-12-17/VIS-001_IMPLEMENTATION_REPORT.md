# VIS-001 implementation report

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Base commit: 05c75434078d3276e6fc2b0e050421a7b85ab282.

Windows capture projects the accepted client coordinate into the verified physical WGC frame via the client screen origin. Pre- and post-capture geometry comparisons include that origin. Pixels outside the visible monitor intersection get no marker. The source pixel center is normalized independently of thumbnail and retained image size. The Editor displays a blue and white overlay with a visibility toggle. The overlay is absent while selecting redactions. PDF emits vector strokes separately from the sanitized image stream.

The optional marker travels with screenshot metadata through local and portable serialization. Existing records without a marker load as before, and absent or out-of-bounds data produces no annotation. Earlier ShowHow builds with strict metadata schemas may reject newer annotated records. Removing an image removes the marker with it. Redaction never restores removed pixels, though its presentation can still show the click location. Marker metadata from imported workflows is display-only. Release candidates should still be visually reviewed before sharing. Replay actions and coordinate rules were untouched by VIS-001.

The targeted automated checks cover fraction and bounds calculations, sanitized image fidelity across package and library round trips, and PDF vector strokes over unchanged decoded image pixels. The [release readiness report](RELEASE_READINESS_REPORT.md) records final command results and the pending desktop scenarios.
