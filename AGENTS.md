# nsh-bevy Development Rules

## Prefer Reusing Bevy for Low-Level Features

Before adding or refactoring any low-level capability, check whether Bevy already provides it. Cross-check the enabled features in [Cargo.toml](Cargo.toml) and the pinned version in [Cargo.lock](Cargo.lock), and inspect the matching Bevy source, official docs, or examples to confirm the API and applicability.

Evaluate solutions in the following order and adopt the first option that meets the requirement:

1. **Built-in Bevy capabilities** — Reuse existing components, systems, and utilities already available under the current configuration.
2. **Optional official Bevy features** — Inspect disabled official modules and enable only the minimal required features.
3. **Mature, compatible Bevy ecosystem crates** — Verify maintenance status, version compatibility, and added dependencies, ensuring compatibility with NSH's host-owned window and GPU device model.
4. **Custom Bevy Plugin** — Reuse existing Bevy systems and implement only the missing pieces.
5. **Direct wgpu implementation** — Use only when none of the above can satisfy the requirement, while respecting NSH's shared device, queue, and render-target lifecycle constraints.

When Bevy covers only part of a requirement, keep the necessary project-specific glue. For example, when reusing mesh ray intersection, still preserve batched instance indices, glTF part mapping, and TSX pointer event semantics.

When choosing a lower-priority option, briefly document the evaluated capabilities and their concrete limitations in the delivery summary. If the decision is based on a performance bottleneck, include measurements; clearly label unmeasured judgments as hypotheses.
