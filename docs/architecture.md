# 渲染和场景同步

## 对外接口

从 `nsh-bevy` 导入。每个逻辑节点需要位于 `Canvas3D` 内部。场景采用右手坐标系，Y 轴向上，相机和灯光朝向原点。

| 组件 | 属性 |
| --- | --- |
| Canvas3D | `class` 默认为 flex-1。speed 为全场景绕 Y 轴旋转的弧度每秒，限制在 -10 到 10，默认为 0。改变 reset 的值可归零角度。 |
| Camera3D | position 三元组，默认相机位于 [4.7, 3.7, 7]。不可与 Y 轴共线。 |
| DirectionalLight | position 三元组，illuminance 单位 lux，范围 0 到 100000。未声明时使用 3100 lux 的默认光源。 |
| Box | 必填 color，position 默认原点，size 为三个方向的边长，默认 [1, 1, 1]。 |
| Sphere | 必填 color，position 默认原点，radius 默认为 0.5。 |

颜色使用 `#RRGGBB`。材质按不透明 UNORM 预览调色，不保证精确的 sRGB 还原。最多一台相机、一盏光和 1024 个模型。方向向量长度须在 0.1 到 1000 之间，几何尺寸（含球直径）须在 0.001 到 1000 之间。

`onRendered({ width, height, backend, count })` 表示 Bevy 已处理新场景或尺寸，不能用作 GPU 完成栅栏。无效数据由 `onFault(message)` 返回，保留上次有效场景。修复数据后可以继续渲染。设备初始化或渲染器失败则需要重新挂载画布。

## 分工

1. TSX 组件通过 NSH Context 注册惰性读取函数，卸载时注销。每个模型在挂载期间拥有稳定的数字 ID。只有场景依赖变化才重新读取并传递完整节点数组，速度和重置计数单独绑定。
2. Rust 在修改 ECS 之前验证完整数组。Graph 按 ID 对比，复用实体、网格和材质句柄，更新变化的属性并销毁消失的节点。全场景共用两份单位网格，模型大小由 Transform 控制。
3. `GpuRenderer::prepare` 接收 NSH 的 Device 与 Queue。额外创建一个 Instance 仅用于枚举，使用 D3D12 Device 的 LUID 和 DXGI 适配器描述匹配。名称、PCI 地址和驱动版本在同一台机器上也可能重复。HAL 的两个 unsafe 代码块只查询标识，借用不超出保护对象的生命周期。
4. 手动初始化 Bevy，禁用独立窗口和流水线渲染。保留 SubApps，由 NSH 的渲染线程驱动。每帧重新绑定 NSH 提供的真实 TextureView 和格式，再调用 update。整个过程无需从 JS 逐帧同步矩阵，也不由扩展读回像素。NSH 的平台合成仍可能回退到读回路径。
5. 旋转使用 NSH 帧时间，单帧增量上限 100 毫秒。静止画布在初始化时最多连续绘制 4 帧，给相机、网格和 PBR 管线准备时间。后续场景变化或尺寸改变时补绘 1 帧。补帧期间收到的变化会合并到当前批次，批次结束时发出 rendered 事件。速度为 0 且批次结束后停止连续请求帧。这个帧数是针对当前版本验证的经验值，升级 Bevy 后应重新检查静止首帧截图。

## 兼容性

项目使用 NSH 0.10.1、Bevy 0.20.1 和共享的 wgpu 30。不要单独升级到依赖 wgpu 31 的 Bevy 开发分支。升级后分别检查原生 crate 和 NSH 生成的 Windows 宿主依赖树。

NSH 暂未提供原始 Adapter 与 Instance，相关上游提案见 [longbridge/nsh#7162](https://github.com/longbridge/nsh/issues/7162)。在上游提供后，优先替换 renderer.rs 中的 DX12 匹配逻辑。Bevy 可能覆盖共享设备上的错误回调，生产环境还需验证多实例和设备丢失处理。
