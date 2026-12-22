# nsh-bevy 本地公开接口

Windows 桌面应用从 `nsh-bevy` 导入 TSX 组件，场景组件放在各自的 Canvas3D 中使用。以下组件均导出对应的 `组件名Props` 类型。保留组件实例，使用 NSH signal 驱动属性。

| 用途 | 组件 | 相关类型 |
| --- | --- | --- |
| 画布与取景 | Canvas3D、Camera3D、OrbitControls | FrameInfo、CameraController、Vec3、RendererState、Benchmark、PerformanceStats |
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

## 多画布和渲染恢复

一个窗口内可以并排挂载多个 Canvas3D，各自需要非零的布局尺寸。使用不同的 testID，每个画布各自创建相机控制器。业务对象 id 和原生场景序号按画布隔离，可在不同画布使用相同的 id。详情见[双画布示例](../examples/playground/src/Compare.tsx)。

```tsx
import { signal } from "nsh";
import { Box, Canvas3D, type RendererState } from "nsh-bevy";

export function Preview() {
  const recover = signal(0);
  function status(info: RendererState) {
    console.log(info.generation, info.state, info.message);
  }
  return (
    <Canvas3D recover={recover()} onRendererState={status}
      onFault={message => console.error(message)}>
      <Box id="part" onClick={() => recover.update(n => n + 1)} />
    </Canvas3D>
  );
}
```

示例通过点击方块演示重建。业务中请把 `recover.update(n => n + 1)` 绑定到画布外的重试按钮，避免出错后无法点击。计数从 0 开始，每次递增触发一次重建，连续修改可能合并。重置视角仍用 `reset` 或 `camera.reset()`。

| RendererState.state | 处理方式 |
| --- | --- |
| ready | 当前一代首次完成场景提交。generation 从 1 开始，重建递增，卸载后重新挂载从 1 开始 |
| recovering | 已开始重建，等待 ready。异步模型可能仍在加载 |
| failed | 初始化失败或当前画布发生渲染错误。保留诊断信息，修复原因后递增 recover |
| deviceLost | 共享设备已失效。停止对旧设备提交，不循环重试。宿主需要提供新设备，无法继续调度时须重新启动应用 |

- failed 和 deviceLost 带可选 message，并继续通过 onFault 兼容已有调用方。场景参数错误、模型加载失败仍使用 onFault 或 onError，修正输入即可，无需重建设备。
- 重建会重新应用最近通过校验的场景、相机取景、环绕状态与场景转角。glTF 重新加载，onLoad 可能再次触发。动画按声明重新开始。未处理的拾取请求和未完成的基准测量会丢弃，请递增 run 重新测量。
- 各画布共享 NSH 设备和队列，分别持有 Bevy 世界和模型资产。多画布会增加内存与渲染负载。不同画布并发时 GPU 队列区间可能包含其他提交。

## 性能监控和基准测试

```tsx
import { signal } from "nsh";
import { Canvas3D, Box, type Benchmark, type PerformanceStats } from "nsh-bevy";

export function Probe() {
  const command = signal<Benchmark>({ run: 1, warmup: 5, frames: 30 });
  function report(s: PerformanceStats) {
    console.log(s.run, s.fps, s.cpuMs, s.p95Ms, s.gpuSpanMs);
  }
  return (
    <Canvas3D renderMode="demand" benchmark={command()}
      onStats={report} onBenchmark={report} onFault={console.error}>
      <Box />
    </Canvas3D>
  );
}
```

- `renderMode` 默认为 `"demand"`。静止后停止连续绘制。动画、加载、必要补帧和测试期间仍调度画面。`"always"` 可持续刷新静态场景，方便观察稳定负载。
- `onStats` 在持续渲染时约每 500 毫秒报告一次，休眠时回报最后一组数据。实时事件 run 为 0。仅监听不会启动连续渲染。关闭监听并取消测试后释放计时缓冲。
- `benchmark` 的 run 使用递增正整数，例如再次调用 `command.set({ run: 2 })`。场景就绪后，默认预热 5 帧，采集 30 帧。warmup 范围为 0 到 600，frames 为 1 到 3600，超出范围会截断。采样期间暂缓实时回调，完成时通过 `onBenchmark` 回报一次。移除命令或设置 run 为 0 可取消。采样中途改变负载或尺寸会混合结果，应以新 run 重新测量。遇到错误请处理 onFault 并在恢复后换新 run。
- 复测时固定构建配置、相机、场景、尺寸与供电模式，每档运行三次，分别比较各指标的中位数。无界面模式下 FPS 受宿主调度影响。计时本身有开销，不用绝对 FPS 作为跨机器的测试阈值。

| PerformanceStats 字段 | 含义 |
| --- | --- |
| run、frames、fps、idle | 运行编号、帧数、按首末帧开始时间间隔计算的渲染速率、是否休眠。单帧或休眠时 fps 为 0 |
| cpuMs、p95Ms、cpuSamplesMs | 原生渲染回调的平均和第 95 百分位毫秒数，以及最近最多 30 帧的有序耗时。包含 Bevy 更新和提交，排除 TSX 准备、回调前的解码和窗口呈现 |
| gpuSpanMs | 最近一次已异步读回的 GPU 队列时间戳区间，单位毫秒。两次提交之间可含空闲或共享队列工作，不能当作纯着色耗时。无样本或缺少时间戳能力时为 null |
| syncMs、full、changedNodes、positionsSent | 最近一次原生场景解码、校验及应用总毫秒数，是否全量，新增、修改和删除的节点合计，跨桥传送的三元组数量。与 GPU 上传量不同 |
| pickUs | 最近一次原生拾取耗时，单位微秒。未拾取时为 null |
| width、height、adapter | 物理像素宽高和 GPU 名称 |
| instances、batches、entities | 批量成员、批次、Bevy 主世界实体数，包含内部实体 |
| meshes、materials、images、models、clips | 主世界网格、标准材质、图像、glTF 和动画片段资产数量。包含引擎默认资源，用同一画布的空场景作为基线，无法直接推算显存 |

运行 `.\dev.ps1 bench` 时，Rust 在同一场景上对照线性扫描和 BVH。每档先单独记录一次包含建树的 cold_us，再用 40 条固定射线核对命中成员并报告中位数和 P95。实验室测试会另行输出当前设备和画布采样，截图在 `examples/playground/.nsh/lab-*.png`。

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
- Performance.test 验证增量改色、按需与持续切换、固定帧数采样、释放与恢复实例。
- Compare.test 验证相机隔离、重建、尺寸变化、右侧重新挂载和明暗主题。verify-compare.ps1 分开比较左右画布。
- dx12_recovery 在测试私有的 DX12 设备上验证单画布错误、共享设备失效和切换设备后的逐像素一致性。
- Render.test 覆盖 glTF 重挂载、嵌套变换、拾取、节点覆盖及相机聚焦。

[截图检查脚本](../examples/playground/scripts/verify-frames.ps1)在 Windows 测试后自动运行。它只比较左侧画布采样点，检查暂停和恢复的一致性以及预期的画面变化。若调整画布比例、相机位置、片段时长或演示内容，需重新核对采样范围和测试预期。它不能证明 GPU 合批次数或帧率。

## 独立工程复查

在另一份 NSH 应用中通过 `nsh add --path C:/nsh-bevy` 引入包。只复制示例的 `assets/pump.glb` 作为测试数据，无需复制 Rust 文件或 TSX 实现。以下步骤可分别检查帧调度、实例隔离和场景切换。

1. 生成 64 × 64 的方块阵列，使用一个 Instances。期望 count 和 instanceCount 均为 4096，batchCount 为 1。对倾斜视角要考虑前排遮挡。
2. 卸载阵列并挂载泵组。期望 count 为 1，两个批量计数均为 0。onLoad 应返回 Disassemble 和 Inspect 两个片段。
3. 以 `animation={{ clip: "Inspect", loop: false }}` 播放一次。Inspect 结束时泵组保持展开，方便验证停帧。将 playing 设置为 false 并递增 restart，确认初始画面恢复。Disassemble 会自行返回原始位置，适合循环演示。
4. 切回阵列并重复点击。验证回调只来自当前挂载的实例。

## 应用边界

当前验证范围为 Windows x64、DX12、单画布及同窗双画布、本地模型和本地路径依赖。未验证跨平台后端、多窗口、真实驱动重置后宿主的自动恢复、蒙皮和形变拾取。含纹理或外部缓冲区的 glTF 必须保留原始目录结构。尚未发布任何包。
