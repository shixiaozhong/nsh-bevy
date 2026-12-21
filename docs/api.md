# nsh-bevy 本地公开接口

Windows 桌面应用从 `nsh-bevy` 导入 TSX 组件，所有组件在一份 Canvas3D 中使用。以下组件均导出对应的 `组件名Props` 类型。保留组件实例，使用 NSH signal 驱动属性。

| 用途 | 组件 | 相关类型 |
| --- | --- | --- |
| 画布与取景 | Canvas3D、Camera3D、OrbitControls | FrameInfo、CameraController、Vec3 |
| 层级、交互 | Group | ObjectProps、TransformProps、PointerEvent3D |
| 几何体与材质 | Box、Sphere、StandardMaterial、Instances | SolidProps、InstancesProps、StandardMaterialProps |
| glTF | GLTFModel、ModelNode | ModelInfo、ModelNodeInfo、AnimationProps |
| 灯光与阴影 | AmbientLight、DirectionalLight、PointLight、SpotLight | 位置用 Vec3，颜色用 #RRGGBB |
| 场景参考 | Ground、Grid、Axes | 世界坐标，Y 向上 |

## 接入约定

1. 挂载前用 `createCameraController()` 创建控制器并传给 Canvas3D.camera。每个画布固定使用一个控制器。挂载后可调用 `fit()`、`focus(id, nodeName?)` 和 `reset()`。
2. 按需声明 OrbitControls。点击最近可见物体时，事件向 Group 传递。业务 id 应唯一，批量对象另看 instanceIndex，模型零件另看 nodeName。点击空白由 Canvas3D.onPointerMissed 处理。
3. GLTFModel 的 src 相对宿主 assets。onLoad 返回节点层级与动画名，按文件内名称控制 ModelNode。模型材质覆盖仅作用于当前实例。未配置 animation 时保持静止。设置 playing 为 false 暂停，restart 递增重播，loop 为 false 时只播放一次。
4. onRendered 的 width、height 是物理像素。count 为场景对象数，含批量成员。batchCount、instanceCount 仅统计 Instances。该事件用于场景和尺寸确认，不能据此测量每秒帧数。onFault 返回场景或设备错误，onError 用于模型加载错误。
5. 框架数据结构、内部数字 ID、Rust 注册模块和 gpuView 属性不是调用方接口。只传递公开属性。运行期范围和默认值见[场景同步说明](architecture.md)。

## 本地验证

在宿主机器安装项目约定的 NSH CLI、Rust MSVC 和 Windows SDK，确认支持 DX12。从仓库根目录运行以下命令。TypeScript 命令使用可用的本地 tsc，不需要更改全局配置。

```powershell
.\dev.ps1 check
tsc -p tsconfig.json --noEmit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
.\dev.ps1 test
```

[类型测试](../tests/public-api.ts)覆盖常用的组件组合、只读坐标和事件字段，也拒绝缺少片段的动画、错误坐标长度和不支持的形状。Windows 测试覆盖以下场景。

- App.test 验证场景入口、播放和重置。
- Lighting.test 从 GLB 中读取 Disassemble，检查播放、暂停、回到首帧、阴影、辅助线和光源切换。
- Field.test 将阵列从 256 个扩到 10000 个，核对中心成员索引、共享材质和缩容。
- Render.test 覆盖 glTF 重挂载、嵌套变换、拾取、节点覆盖及相机聚焦。

[截图检查脚本](../examples/playground/scripts/verify-frames.ps1)在 Windows 测试后自动运行。它只比较左侧画布采样点，检查暂停和恢复的一致性以及预期的画面变化。若调整画布比例、相机位置、片段时长或演示内容，需重新核对采样范围和测试预期。它不能证明 GPU 合批次数或帧率。

## 独立工程复查

在另一份 NSH 应用中通过 `nsh add --path C:/nsh-bevy` 引入包。只复制示例的 `assets/pump.glb` 作为测试数据，无需复制 Rust 文件或 TSX 实现。以下步骤可分别检查帧调度、实例隔离和场景切换。

1. 生成 64 × 64 的方块阵列，使用一个 Instances。期望 count 和 instanceCount 均为 4096，batchCount 为 1。对倾斜视角要考虑前排遮挡。
2. 卸载阵列并挂载泵组。期望 count 为 1，两个批量计数均为 0。onLoad 应返回 Disassemble 和 Inspect 两个片段。
3. 以 `animation={{ clip: "Inspect", loop: false }}` 播放一次。Inspect 结束时泵组保持展开，方便验证停帧。将 playing 设置为 false 并递增 restart，确认初始画面恢复。Disassemble 会自行返回原始位置，适合循环演示。
4. 切回阵列并重复点击。验证回调只来自当前挂载的实例。

## 应用边界

当前验证范围为 Windows x64、DX12、单画布、本地模型和本地路径依赖。未验证跨平台后端、多个并发画布、设备丢失恢复、蒙皮和形变拾取。含纹理或外部缓冲区的 glTF 必须保留原始目录结构。尚未发布任何包。
