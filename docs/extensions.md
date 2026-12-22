# 原生插件接入

如果只需要转台、条纹、双色调和副相机，可以直接使用[内置 TSX 组件](api.md#扩展机制与自定义材质)。当应用需要自己的 Bevy 系统、材质或后处理时，将插件链接进宿主，在创建第一个画布之前调用 `nsh_bevy::extensions::register_plugin`。宿主和插件需要使用同一份 nsh-bevy crate 与同一版本的 Bevy。当前项目锁定 Bevy 0.20.1。

## 注册组件

下面的插件根据业务参数控制一个组的可见性。构造函数接收经过 Serde 解码的参数，返回组件或错误。系统只在参数发生变化时更新可见性。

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
        *visibility = if display.visible { Visibility::Inherited } else { Visibility::Hidden };
    }
}

// 在宿主的原生初始化入口调用一次，向调用方传递注册错误。
pub fn install_scene_plugins() -> Result<(), String> {
    register_plugin::<DisplayPlugin>()
}
```

TSX 调用与普通 Group 一样支持嵌套。下面的示例假设宿主已经调用了 `install_scene_plugins()`。

```tsx
import { Box, NativeComponent } from "nsh-bevy";

function Part(props: { visible: boolean }) {
  return <NativeComponent name="factory.display" params={{ visible: props.visible }}>
    <Box size={[1, 2, 1]} />
  </NativeComponent>;
}
```

- `register_plugin::<P>()` 注册实现 Plugin 和 Default 的插件类型。进程内同一类型只注册一次，重复调用返回错误。注册只影响随后构建的 Bevy App。插件安装在 DefaultPlugins 之后、App.finish 之前。
- 每个画布独立构造 App 和组件表。设备恢复时重新安装插件，并重放最新场景声明。不要跨画布或设备保存 Entity、Handle 或 GPU 资源。原生系统的临时状态不会写回 TSX。
- 名称长度为 1 到 96 字节，不能全是空白。同类名称重复会导致画布初始化失败。业务插件建议使用带项目前缀的名称。内置组件名为 `turntable`，材质名为 `bands`、`renderTexture`，后处理名为 `duotone`。
- 参数构造函数可能在同一声明的多次场景提交中执行，应保持无副作用。使用组件自己的类型，避免覆盖框架维护的 Transform、Visibility、ChildOf 等基础组件。删除节点时由 Bevy 清理其组件，插件可通过移除观察器清理其他关联资源。
- NSH 拥有窗口、设备和队列。插件应使用当前 App 的资源，避免创建主窗口、调用 App.run 或单独提交呈现。按需模式静止时不运行 Update，需连续更新的示例应设置 `renderMode="always"`。

## 注册材质和后处理

| 接口 | Rust 侧 | TSX 侧 |
| --- | --- | --- |
| register_material | 构造自定义 Material。框架安装对应的 MaterialPlugin，并在网格实体上绑定 MeshMaterial3d。 | ShaderMaterial 的 name 选择注册项，uniforms 提供参数。 |
| register_post_process | 构造 FullscreenMaterial。框架安装 FullscreenMaterialPlugin，将效果挂在主相机上。 | PostProcess 的 name 选择注册项，uniforms 提供参数。 |

完整代码见 [SceneMaterials](../src/shaders.rs)。`bands` 通过 AsBindGroup 把颜色和频率打包到第 0 个 uniform 绑定，[片元着色器](../src/bands.wgsl) 使用 Bevy 0.20.1 材质绑定组 3 和默认网格顶点输出。`duotone` 使用 ExtractComponent 和 ShaderType，[全屏着色器](../src/duotone.wgsl) 在绑定组 0 读取场景纹理、采样器和参数，采用 Bevy 默认的 Core3d 色调映射前执行顺序。

编写新材质时，为每个着色器使用不同的资源标识，在插件初始化期间注册着色器和构造函数。内置实现通过 `include_str!` 与 `Shader::from_wgsl` 嵌入源文件，随包分发。TSX 不接受任意着色器源码或可执行函数。自定义着色器若改变顶点位置或丢弃片元，CPU 拾取仍依据原始三角网格。

调试时可对照 [扩展示例](../examples/playground/src/Extensions.tsx) 和 [Windows 回归测试](../examples/playground/Extensions.test.tsx)。测试在同一画布上切换材质和副相机，最后重建画布，比较恢复前后的截图。
