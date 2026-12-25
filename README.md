# nsh-bevy

混合型 NSH 3D 组件库。在 TSX 中声明相机、光照和几何体，Bevy 直接渲染到 NSH 的 `gpuView`。库不创建窗口，不调用 `mount`，由宿主应用负责布局和交互。

## 接入现有应用

需要 NSH CLI 0.11.0 和 Rust 工具链，库使用 Bevy 0.20.1。Windows（DX12）需要 MSVC 与 Visual Studio C++ Build Tools（含 Windows SDK）；macOS（Metal）需要 Xcode Command Line Tools；Web（WebGPU）需要 `rustup target add wasm32-unknown-unknown`、`clang`、`llvm-ar` 及与运行时同版本的 `wasm-bindgen-cli`。首次接入会编译原生或 Web 运行时，纯 TSX 热更新无法向旧宿主添加原生渲染器。

在**应用目录**执行，路径指向本仓库根目录。开发期间请保留该目录。

```powershell
nsh add --path C:/nsh-bevy
```

将以下组件放在有高度的容器内，例如全屏的 `<View class="flex-1">`。已有窗口只需挂载一次。

```tsx
import { Box, Camera3D, Canvas3D, DirectionalLight, Sphere } from "nsh-bevy";

export function Scene() {
  return (
    <Canvas3D speed={0.62} onFault={(message) => console.error(message)}>
      <Camera3D position={[4, 3, 7]} />
      <DirectionalLight position={[2, 6, 4]} illuminance={3100} />
      <Box position={[-1, 0, 0]} size={[1.4, 1.4, 1.4]} color="#419FFF" />
      <Sphere position={[1, 0, 0]} radius={0.8} color="#FF7429" />
    </Canvas3D>
  );
}
```

执行 `nsh check` 和 `nsh run --target windows`（macOS 使用 `--target macos`，WebGPU 使用 `--target web`）。无需复制 TSX、修改宿主 Rust 代码或单独添加 `nsh-bevy-native`。如果之前手工接入过旧 Demo，请先移除旧原生依赖和复制的桥接文件，将业务导入改到 `nsh-bevy`，避免重复注册。

## 应用实验室

运行 `.\dev.ps1 run`（Windows）或 `./dev.sh run`（macOS / POSIX），进入“应用实验室”，选择数字孪生、变换编辑、装配检查、画质、场景调度、存档、运行时、扩展或模拟。示例和使用限制见[应用实验室指南](docs/studio.md)。

## 验证与本地分发

Windows 可运行 `.\dev.ps1 verify`，macOS / POSIX 环境可运行 `./dev.sh verify`，串行执行类型、格式、Clippy、Rust、设备恢复（Windows）、Playground UI 与画布截图检查。需要制作本地 nshm 源码包时，Windows 可运行 `.\distribute.ps1 -SmokeTest`（支持 `-Target windows|web`），macOS / POSIX 环境可运行 `./distribute.sh --smoke-test`（支持 `--target macos|web`），均从本地 HEAD 导出并用新建的最小应用验证接入。详见[环境兼容性与分发说明](docs/distribution.md)。

## 第十五阶段 · 组件生态

进入“应用实验室 → 模拟”，启动落球、切换粒子、选取立体文字。场景调试器显示实际位置、速度和休眠状态，可聚焦所选对象。“灯光与动画”支持暂停并定位到第 1 秒。

- [组件与动画 API](docs/api.md#物理粒子和立体文字) 包含 `Physics`、`RigidBody`、`ParticleEmitter`、`Text3D`、`onInspect` 和 glTF 动画的 `time`、`fadeMs`。
- [模拟示例](examples/playground/src/Simulation.tsx) 和 [Windows 回归](examples/playground/Simulation.test.tsx) 演示如何观察、控制和复位。

## 第十四阶段 · 扩展机制与自定义材质

运行 `.\dev.ps1 run`，进入“应用实验室 → 扩展”。切换球体的宽纹、细纹和标准材质，转动展台，再切换右侧屏幕的副相机视角。打开双色调后重建画布，可以检查材质、相机和后处理的恢复情况。

- [TSX 接口](docs/api.md#扩展机制与自定义材质) 提供 NativeComponent、ShaderMaterial、PostProcess 和 RenderTexture。
- [原生插件接入](docs/extensions.md) 介绍如何在自己的 Rust 插件中注册组件、材质和后处理。内置示例可直接在 TSX 中使用。
- [交互示例](examples/playground/src/Extensions.tsx) 与 [Bevy 实现](src/shaders.rs) 使用同一套注册接口。

## 第十三阶段 · 资源预加载和实例更新

在 `examples/playground` 目录运行 `nsh run fixtures/Resources.tsx --target windows`。点击“移动实例”和“查询位置”，观察同一块梯形在新位置的命中下标和传输坐标数。点击“应用资源”即可使用已加载的泵组和贴图。

- [资源与实例接口](docs/api.md#资源预加载和实例更新) 介绍 `useGLTF`、`useTexture`、自定义网格和实例属性。
- [可运行示例](examples/playground/fixtures/Resources.tsx) 演示用 `updates` 修改指定下标，移除覆盖项后恢复原始状态。

## 第十二阶段 · 相机与交互

运行 `.\dev.ps1 run`，进入“应用实验室 → 变换编辑”。在透视、正交、正面之间切换，选择“移动”后抓住蓝色零件沿屏幕平面拖动。拖动背景仍能旋转相机。需要精确调整时使用轴手柄或侧栏微调。

- [相机、指针与射线查询](docs/api.md#相机指针与射线查询) 介绍相机过渡、指针捕获、拖拽和按距离查询命中。
- [变换编辑示例](examples/playground/src/Editor.tsx) 和 [射线查询示例](examples/playground/fixtures/Navigation.tsx) 展示如何把这些能力接到应用中。

## 第十一阶段 · 场景运行时

运行 `.\dev.ps1 run`，进入“应用实验室 → 运行时”。启动转子后，`useFrame` 按 NSH 帧间隔驱动转动。升降护罩时，两个独立对象只需提交一次目标变换，由 Bevy 完成补间。暂停、复位或切换页面可观察订阅的生命周期。

- [运行时接口](docs/api.md#场景运行时) 提供对象引用、按 ID 查询、批量更新和本地变换控制。
- [转子试验台](examples/playground/src/RuntimeLab.tsx) 展示帧回调与原生补间同时工作。

## 第十阶段 · 材质工坊

运行 `.\dev.ps1 run`，打开“材质工坊”。用同一个三叶结对比编织、铜金属和蓝釉，切换“关闭”和“摄影棚”观察环境反射。“全景”同时显示背景。可切换圆环、开启发光、隐藏轨迹，拖动旋转并点击曲面或轨迹检查拾取。

- [Mesh 和 Line](docs/api.md#自定义几何体与贴图) 支持局部变换、分组、取景和指针事件。修改材质时保留顶点数组引用，可省去几何数据传输。
- [工坊源码](examples/playground/src/Workshop.tsx) 展示 UV、法线、金属粗糙度、发光贴图和 HDR 环境光照。示例自带原创贴图，可在仓库根目录用 `cargo run --locked --example make_maps` 重新生成，命令会覆盖示例中的五个贴图文件。
- 应用自行提供 `assets` 内的文件。相对路径从宿主工程解析。纹理异步加载，加载失败由 `Canvas3D.onFault` 报告。

## 第九阶段 · 双画布与渲染恢复

在仓库根目录运行 `.\dev.ps1 run`，选择“双画布对比”。装配视图和检修视图分别加载相同的泵组，各自管理相机、选中状态和节点变换。可以聚焦左侧电机、重建左侧，再收起右侧观察画布尺寸变化。默认按需渲染。

使用 `Canvas3D.onRendererState` 观察每个画布的初始化次数和状态。设备仍可用时，递增 `recover` 可单独重建对应的 Bevy 世界。设备丢失后需要宿主提供可用的新设备，组件会在拿到新设备时恢复场景。详见[恢复约定](docs/api.md#多画布和渲染恢复)。

`.\dev.ps1 test` 包含双画布交互与截图比对，以及隔离的 DX12 设备切换测试。可以单独运行 `cargo test --locked dx12_recovery -- --ignored`。该测试只销毁测试进程创建的离屏逻辑设备。

## 第八阶段 · 性能实验室

在仓库根目录运行 `.\dev.ps1 run`，从场景控制进入“性能实验室”。选择 1 千、1 万或 5 万个实例，点击方块检查拾取，切换材质查看传输量，释放实例检查资源计数。默认按需绘制，支持持续刷新和预热 5 帧后的 30 帧测试。GPU 队列时间依赖设备时间戳能力。

运行 `.\dev.ps1 bench` 可复现 CPU 射线对照测试和 Windows 实验室测试。常规回归使用 `.\dev.ps1 test`。两者都需要 Windows DX12。指标含义和复测方法见[性能接口](docs/api.md#性能监控和基准测试)。

## 第七阶段 · 本地接入与回归检查

从包名 `nsh-bevy` 导入组件和类型。每个组件均提供同名的 Props 类型，例如 `InstancesProps`、`GLTFModelProps` 和 `SpotLightProps`。完整列表与使用约定见[公开接口](docs/api.md)。

- 用 `.\dev.ps1 check` 生成宿主类型并检查示例。根目录 `tsconfig.json` 同时包含[类型契约测试](tests/public-api.ts)，可用 TypeScript 执行 `tsc -p tsconfig.json --noEmit`。
- 用 `.\dev.ps1 test` 验证 Rust、Windows 原生交互和渲染。脚本会在示例的 `.nsh` 中生成截图，并比较场景区域。运行需要 Windows DX12，默认无界面，不启动浏览器。
- 目前仅通过本地路径接入。独立工程按需复制自有模型资源，在宿主目录运行 NSH 命令。库不依赖任何独立验证工程。

## 第六阶段 · 批量场景

“批量场景”提供 256、2500 和 10000 个方块。相同几何体和材质使用一个 Instances 节点，传入本地坐标数组。下标从零开始。

```tsx
import { Canvas3D, Instances, type Vec3 } from "nsh-bevy";

const samples: Vec3[] = Array.from({ length: 10000 }, (_, i) =>
  [(i % 100 - 50) * 0.06, 0, (Math.floor(i / 100) - 50) * 0.06]);

export function ArrayScene() {
  return (
    <Canvas3D onRendered={f => console.log(f.instanceCount, f.batchCount)}>
      <Instances id="sensors" positions={samples} size={[0.05, 0.05, 0.05]}
        color="#39BDFF" onClick={e => console.log(e.id, e.instanceIndex)} />
    </Canvas3D>
  );
}
```

## 第五阶段 · 灯光与动画

从示例的“灯光与动画”进入泵组拆装实验。切换主光源、阴影和参考线，播放、暂停或回到首帧。动画数据位于示例的 `assets/pump.glb` 内，与画布旋转速度独立。Disassemble 循环拆装，Inspect 用于单次展开并停留在检修姿态。

```tsx
import { AmbientLight, Axes, Canvas3D, DirectionalLight, GLTFModel, Grid, Ground,
  OrbitControls, PointLight, SpotLight } from "nsh-bevy";

export function Studio() {
  return (
    <Canvas3D onFault={console.error}>
      <OrbitControls />
      <AmbientLight brightness={180} />
      <DirectionalLight position={[-4, 6, 3]} shadows />
      <PointLight position={[-2, 3, 1]} intensity={18000} color="#FFB15A" />
      <SpotLight position={[2, 5, 2]} target={[0, 0, 0]} angle={0.6} />
      <Ground y={-1.29} />
      <Grid y={-1.28} />
      <Axes position={[-3, -1.26, 1.6]} />
      <GLTFModel src="pump.glb" onLoad={m => console.log(m.animations)}
        animation={{ clip: "Disassemble", playing: true, loop: true, speed: 1 }} />
    </Canvas3D>
  );
}
```

## 第四阶段 · 三维设备查看器

运行 `.\dev.ps1 run`，点击场景控制旁的“三维设备查看器”。左侧结构来自本地 `assets/pump.glb` 的加载事件。在树中选择“驱动电机”或直接点击网格，右侧可聚焦、抬起、隐藏零件，或模拟红色告警。试试选中“出口法兰”后聚焦。点击“全部还原”恢复模型与相机。

示例自带泵组，运行不需要 Python。需要修改几何结构时，可编辑 `examples/playground/scripts/generate-pump.py` 并用 Python 3 重新生成该资产。

```tsx
import { signal } from "nsh";
import { Canvas3D, createCameraController, GLTFModel, ModelNode, OrbitControls } from "nsh-bevy";

export function Pump() {
  const camera = createCameraController();
  const selected = signal("");
  return (
    <Canvas3D camera={camera} onPointerMissed={() => { selected.set(""); camera.reset(); }}>
      <OrbitControls minDistance={0.25} maxDistance={35} />
      <GLTFModel id="pump" src="pump.glb"
        onLoad={(model) => { console.log(model.nodes); camera.fit(); }}
        onError={(message) => console.error(message)}
        onClick={(e) => {
          selected.set(e.nodeName ?? "");
          camera.focus(e.id, e.nodeName);
        }}>
        <ModelNode name="Motor" visible highlighted={selected() === "Motor"} />
        <ModelNode name="Outlet" highlighted={selected() === "Outlet"} />
      </GLTFModel>
    </Canvas3D>
  );
}
```

将示例的 `pump.glb` 放在宿主的 `assets` 目录下。上例演示两个具名零件的高亮。完整的[查看器](examples/playground/src/Viewer.tsx)根据实际加载的节点列表生成控制项。相机使用可见包围盒取景，操作一次后仍可拖动环绕。

## 第三阶段 · 拾取、事件与材质

从旧版本升级时，在应用目录重新执行 `nsh add --path C:/nsh-bevy`，然后重启 Windows 宿主。原有 `color` 简写仍可使用。示例中点击球体切换材质，点击背景取消选择。

```tsx
import { signal } from "nsh";
import { Canvas3D, OrbitControls, Sphere, StandardMaterial } from "nsh-bevy";

export function Inspector() {
  const selected = signal(false);
  const hover = signal(false);
  return (
    <Canvas3D onPointerMissed={() => selected.set(false)}>
      <OrbitControls />
      <Sphere id="core" radius={1.2}
        onPointerEnter={() => hover.set(true)}
        onPointerLeave={() => hover.set(false)}
        onClick={() => selected.update(v => !v)}>
        <StandardMaterial color={selected() ? "#10D4BA" : "#FF7327"}
          metalness={0.3} roughness={0.45} opacity={selected() ? 0.72 : 1}
          emissive={hover() ? "#554220" : "#000000"} />
      </Sphere>
    </Canvas3D>
  );
}
```

- `Box`、`Sphere`、`GLTFModel` 和 `Group` 支持 `id`、`onClick`、`onPointerEnter`、`onPointerLeave`、`onPointerMove`。事件从最近命中的对象向父组传递。用 `event.stopPropagation()` 停止当前事件，拖动相机不会触发选中。
- `PointerEvent3D` 包含目标 `id`、当前处理者 `currentTargetId`、世界坐标 `position`、到相机的距离 `distance` 和可选的 glTF 节点名 `nodeName`。建议给业务对象提供唯一字符串 ID。
- `Box` 和 `Sphere` 可使用一个 `StandardMaterial` 子组件，或传 `material={{ color: "#26A1FF", roughness: 0.4 }}`。glTF 默认保留文件材质，ModelNode 可逐个覆盖。范围、默认值和拾取限制见[接口说明](docs/architecture.md)。

## 第二阶段 · 层级、相机和本地模型

将一个受信任的 glTF 2.0 模型放到**应用工作目录**的 `assets/` 下。在应用根目录运行 `nsh run --target windows`。可直接使用示例目录内的 `assets/aster.glb`。若从早期工程升级，再执行一次 `nsh add --path C:/nsh-bevy` 更新锁文件和宿主，保留原有 TypeScript 导入。

```tsx
import { Canvas3D, Camera3D, GLTFModel, Group, OrbitControls, Sphere } from "nsh-bevy";

export function Flight() {
  return (
    <Canvas3D onFault={(message) => console.error(message)}>
      <Camera3D position={[4, 3, 7]} />
      <OrbitControls target={[0, 0, 0]} minDistance={3} maxDistance={20} />
      <Group position={[0, 0.2, 0]} rotation={[0, 0.4, -0.2]} scale={1.15}>
        <GLTFModel src="aster.glb" />
        <Sphere position={[0, -1.65, 0]} radius={0.13}
          scale={[1, 1.6, 1]} color="#44CAFF" />
      </Group>
    </Canvas3D>
  );
}
```

- `Group` 可嵌套。`Group`、`Box`、`Sphere`、`GLTFModel` 共用 `TransformProps`。XYZ 欧拉角使用弧度，缩放可传统一数值或三元组。几何体先应用 size 或直径，再应用局部缩放。
- 添加一份 `OrbitControls` 后，左键拖动环绕，右键或 Shift + 左键平移，滚轮缩放。`enabled={false}` 暂停输入。改变 `Canvas3D.reset` 可同时重置相机和场景旋转。
- `GLTFModel` 使用相对路径，支持 `.glb` 和 `.gltf`。外部 .bin 和贴图需保留相对目录。省略 `scene` 时使用文件默认场景，没有默认场景时使用首个场景。显式索引从 0 开始。相机、灯光由画布控制。模型加载失败会触发 `onFault`。
- 文件支持从桌面应用 `assets/` 目录读取或通过 NSH `?url` 静态导入的 `asset:/` URI（适配桌面与 WebGPU），不提供任意远程 HTTP 下载。

## 示例和测试

`examples/playground` 是完整的场景实验室，通过相对路径 `../..` 引用本库。它包含魔方、星轨、峰阵和飞船。切换到“设备”可悬停提亮、点击选中整组零件，切换哑光、金属和半透明外壳，或点击背景清空选择。在仓库根目录运行以下命令（Windows 使用 `.\dev.ps1`，macOS / POSIX 使用 `./dev.sh`）。

```bash
./dev.sh check
./dev.sh test
./dev.sh run
```

脚本只在运行期间设置项目内的 Cargo 构建缓存和调试符号选项。也可以进入 `examples/playground` 使用 NSH CLI。Rust 单元测试可在根目录运行 `cargo test --locked`。

用可见窗口验证 DX12 时，保留运行中的示例，另开终端执行以下命令。将端口替换为启动日志中的实际端口。脚本切换模型、配色和旋转状态，检查 27、25、49、3 个对象的回调，把截图保存在示例的 `.nsh` 中。

```powershell
Set-Location C:\nsh-bevy\examples\playground
Get-Content -Raw -Encoding utf8 scripts/verify-window.js | nsh test --attach=8790
```

## 包结构和边界

- `Cargo.toml` 定义包名、版本、原生依赖。`nsh.json` 把公共入口 `nsh-bevy` 映射到 `src/index.tsx`。
- `src/index.tsx` 导出组件和 TypeScript 类型，内部导入 `nsh-bevy-native`。`src/lib.rs` 注册 `bevy.scene`。
- `src/device.rs` 管理共享设备的错误通知。`src/renderer.rs` 处理设备匹配、渲染目标和帧调度。`src/graph.rs` 校验场景、同步 ECS 和复用材质。`src/model.rs` 负责 glTF 实例和加载状态。`src/animation.rs` 绑定实例动画，`src/environment.rs` 管理照明和辅助几何，`src/instances.rs` 复用批量对象。`src/nodes.rs` 处理节点覆盖，`src/camera.rs` 计算取景。`src/geometry.rs` 构造自定义三角网格和线条，`src/texture.rs` 加载贴图与环境光，`src/material.rs` 处理材质，`src/picking.rs` 执行射线拾取。
- [组件参数和设备限制](docs/architecture.md) · [示例交互设计](examples/playground/DESIGN.md)

已验证 Windows DX12、macOS Metal 与浏览器 WebGPU 下的单画布、同窗双画布和本地路径依赖（模型、贴图与 HDR 支持相对路径或 NSH `?url` 导入的 `asset:/` URI）。私有仓库存放源码，尚未发布组件包。未验证 Linux、移动端或显卡驱动实际重置后的宿主自动恢复。
