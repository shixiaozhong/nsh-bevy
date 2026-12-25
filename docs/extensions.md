# Native Plugin Integration

If you only need the built-in `turntable`, `bands`, `duotone`, and `RenderTexture` extensions, use the [built-in TSX components](api.md#extensions-and-custom-materials) directly. When your application needs custom Bevy systems, materials, or post-processing passes, link your plugin crate into the host and call `nsh_bevy::extensions::register_plugin` before the first canvas is created. Host and plugin must share the same `nsh-bevy` crate and Bevy version (currently pinned to Bevy `0.20.1`).

## Registering a Component

The following plugin controls a group's visibility from JSON parameters decoded via Serde. Its system only updates `Visibility` when the component changes:

```rust
use bevy::prelude::*;
use nsh_bevy::extensions::{register_component, register_plugin};
use serde::Deserialize;

#[derive(Component, Deserialize)]
#[serde(deny_unknown_fields)]
struct Display {
    visible: bool,
}

#[derive(Default)]
struct DisplayPlugin;

impl Plugin for DisplayPlugin {
    fn build(&self, app: &mut App) {
        register_component(app, "factory.display", |p: Display| Ok(p));
        app.add_systems(Update, update_display);
    }
}

fn update_display(mut query: Query<(&Display, &mut Visibility), Changed<Display>>) {
    for (display, mut visibility) in &mut query {
        *visibility = if display.visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

// Call once from the host's native startup hook and propagate any registration error.
pub fn install_scene_plugins() -> Result<(), String> {
    register_plugin::<DisplayPlugin>()
}
```

On the TSX side, `NativeComponent` supports nesting just like `Group` (assuming the host has called `install_scene_plugins()`):

```tsx
import { Box, NativeComponent } from "nsh-bevy";

function Part(props: { visible: boolean }) {
  return (
    <NativeComponent name="factory.display" params={{ visible: props.visible }}>
      <Box size={[1, 2, 1]} />
    </NativeComponent>
  );
}
```

- `register_plugin::<P>()` registers a plugin type implementing `Plugin + Default`. Each type may be registered once per process; duplicate calls return an error. Registration affects Bevy `App` instances built afterward, installed after `DefaultPlugins` and before `App::finish`.
- Each canvas builds its own Bevy `App` and extension catalog. On device recovery, plugins are reinstalled and the latest validated scene is replayed. Never cache `Entity`, `Handle`, or GPU resources across canvases or devices. Transient native state is not synced back to TSX.
- Extension names must be 1–96 bytes and non-blank. Duplicate names within the same kind cause canvas initialization to fail. Use a project prefix for custom plugins. Built-in names are `turntable` (component), `bands` and `renderTexture` (materials), and `duotone` (post-process).
- Parameter constructors may run across repeated scene commits for the same declaration and should stay side-effect-free. Use your own component types instead of overwriting framework-managed `Transform`, `Visibility`, or `ChildOf` components. Bevy cleans up components when a node is removed; use removal observers for auxiliary resources.
- NSH owns the window, device, and queue. Plugins must use the active `App`'s resources and must not create primary windows, call `App::run`, or submit separate present calls. On-demand canvases stop running `Update` while idle; continuous effects should use `renderMode="always"`.

## Registering Materials and Post-Processing

| API | Rust Side | TSX Side |
| --- | --- | --- |
| `register_material` | Constructs a custom `Material`. The framework installs `MaterialPlugin` and attaches `MeshMaterial3d` on mesh entities. | `ShaderMaterial` selects the registered entry via `name` and passes `uniforms`. |
| `register_post_process` | Constructs a `FullscreenMaterial`. The framework installs `FullscreenMaterialPlugin` and attaches the effect to the main camera. | `PostProcess` selects the registered entry via `name` and passes `uniforms`. |

See [src/shaders.rs](../src/shaders.rs) for the complete built-in implementation. `bands` packs colors and frequency into bind group 3 binding 0 via `AsBindGroup` with [src/bands.wgsl](../src/bands.wgsl) using Bevy 0.20.1's default mesh vertex output. `duotone` uses `ExtractComponent` and `ShaderType`, reading the scene texture, sampler, and uniforms in bind group 0 via [src/duotone.wgsl](../src/duotone.wgsl) before Bevy's Core3d tonemapping pass.

When authoring new shaders, assign each shader a unique asset ID and register both the shader and material factory during plugin setup. Built-in shaders are embedded via `include_str!` and `Shader::from_wgsl` so they ship inside the crate. TSX never accepts raw shader source or executable code. If a custom shader displaces vertices or discards fragments, CPU picking still intersects the original triangle mesh.

For reference and testing, see [Extensions.tsx](../examples/playground/src/Extensions.tsx) and [Extensions.test.tsx](../examples/playground/Extensions.test.tsx), which toggle materials, secondary camera views, post-processing, and full canvas rebuilds on one canvas.
